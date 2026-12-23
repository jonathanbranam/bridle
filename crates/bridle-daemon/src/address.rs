//! Where a typed address goes (docs/design/agent-addressing.md, "Sending" and "Unknown,
//! ambiguous and old addresses"). Nothing is guessed, and every refusal names a form that works.
//! The daemon does this as well as the CLI because a spawned agent's CLI cannot read the machine
//! config, and because `--watcher` and `ask --to` arrive here as typed.

use std::collections::BTreeSet;

use bridle_api::address::{self, Known};
use bridle_api::machines::{MachineMap, machine_home};

use crate::server::{ApiError, AppState, canonical_target};
use crate::wake::ORCHESTRATOR;

pub(crate) enum Dest {
    /// A target on this daemon, to resolve as usual.
    Here(String),
    /// `to` on `project`'s daemon, through the outbox.
    There { project: String, to: String },
}

pub(crate) struct Resolved {
    pub dest: Dest,
    /// Told to the sender: the `name@project` to use instead of an old `name@machine`.
    pub note: Option<String>,
}

impl Resolved {
    fn here(to: impl Into<String>) -> Self {
        Self {
            dest: Dest::Here(to.into()),
            note: None,
        }
    }
}

pub(crate) async fn resolve(state: &AppState, raw: &str) -> Result<Resolved, ApiError> {
    let full = canonical_target(&state.store, raw).await?;
    let Some((name, at)) = address::split(&full) else {
        if address::bare(&full) == "system" {
            return Err(system_is_no_recipient());
        }
        return Ok(Resolved::here(full));
    };
    let bare = address::bare(name);
    if bare == "system" {
        return Err(system_is_no_recipient());
    }
    let here = state.project.as_str();
    let home = state.outbox.bridle_home();
    let mut known = Known::load(home);
    known.projects.insert(here.to_string());

    // A token here for the exact label (for a named advisor, the shared advisor's) is a visitor.
    let owner = bare.split('/').next().unwrap_or(bare);
    let visitor = state
        .store
        .external_exists(&format!("{owner}@{at}"))
        .await?;
    let mut wrote_from = BTreeSet::new();
    let mut labels = vec![full.clone()];
    if !name.starts_with("external:") && bare != "human" {
        labels.push(format!("agent:{bare}@{at}"));
    }
    for label in &labels {
        wrote_from.extend(state.store.forwarded_projects_of(label).await?);
    }

    let is_project = known.projects.contains(at);
    let is_machine = known.machines.contains(at) || visitor || !wrote_from.is_empty();
    if !is_machine {
        if !is_project {
            return Err(ApiError::not_found(address::no_project(at)));
        }
        return on_project(state, name, at).await;
    }

    // The machine reading. There is one orchestrator per machine, so it is never ambiguous; a
    // named advisor shares its token's home with the others, so only its own mail places it.
    let mut candidates = wrote_from.clone();
    if name == ORCHESTRATOR {
        candidates.clear();
        let theirs = format!("{at}-home");
        if !visitor && known.projects.contains(&theirs) {
            candidates.insert(theirs);
        }
    } else if !bare.contains('/')
        && let Some(recorded) = state.store.visitor_home(&full).await?
    {
        candidates.insert(recorded);
    }

    if is_project {
        if candidates.iter().all(|p| p == at) {
            return on_project(state, name, at).await;
        }
        candidates.insert(at.to_string());
        return Err(ambiguous(at, bare, &candidates));
    }
    let mut candidates = candidates.into_iter();
    let Some(project) = candidates.next() else {
        // A visitor nobody has heard from yet reads its mail here.
        if visitor {
            return Ok(Resolved::here(full));
        }
        return Err(ApiError::not_found(format!(
            "'{at}' is a machine, not a project: address {bare} by the project it listens on, \
             `{bare}@<project>`; `bridle recipients` lists projects"
        )));
    };
    let rest: BTreeSet<String> = candidates.collect();
    if !rest.is_empty() {
        let mut all = rest;
        all.insert(project);
        return Err(ambiguous(at, bare, &all));
    }
    let note = Some(format!(
        "'{at}' is a machine, not a project: send to {bare}@{project} next time"
    ));
    // Known only from its token's home: the ordinary visitor forwarding handles that.
    if !wrote_from.contains(&project) && name != ORCHESTRATOR {
        return Ok(Resolved {
            dest: Dest::Here(full),
            note,
        });
    }
    let mut resolved = on_project(state, name, &project).await?;
    resolved.note = note;
    Ok(resolved)
}

/// `name` on `project`'s daemon, which may be this one.
async fn on_project(state: &AppState, name: &str, project: &str) -> Result<Resolved, ApiError> {
    if project == state.project {
        return Ok(Resolved::here(canonical_target(&state.store, name).await?));
    }
    let home = state.outbox.bridle_home();
    if name == ORCHESTRATOR
        && let Some(theirs) = machine_home(home).home
        && theirs != project
        && MachineMap::load(home).is_ok_and(|m| matches!(m.remote(project), Ok(None)))
    {
        return Err(ApiError::bad_request(format!(
            "'{project}' is not this machine's home project; send to `orchestrator@{theirs}`"
        )));
    }
    state.outbox.check_destination(project).map_err(|why| {
        ApiError::bad_request(format!(
            "can't deliver to {}@{project} from '{}': {why}",
            address::bare(name),
            state.project
        ))
    })?;
    Ok(Resolved {
        dest: Dest::There {
            project: project.to_string(),
            to: name.to_string(),
        },
        note: None,
    })
}

fn ambiguous(machine: &str, name: &str, projects: &BTreeSet<String>) -> ApiError {
    let list: Vec<String> = projects.iter().map(|p| format!("{name}@{p}")).collect();
    ApiError::bad_request(format!(
        "'{machine}' is a machine, and {name} on it could be: {}.\nSend to one of those.",
        list.join(", ")
    ))
}

fn system_is_no_recipient() -> ApiError {
    ApiError::bad_request("system is a sender only, never a recipient")
}

/// Refuses a bare `to` that nobody here would read, naming the project where the daemon knows
/// one. A named advisor that has no mail here and isn't running, but has written from another
/// project, is such a name even though its shared inbox exists here.
pub(crate) async fn check_local(state: &AppState, to: &str) -> Result<(), ApiError> {
    if to.contains('@') || to == "human" || to.starts_with("role:") {
        return Ok(());
    }
    let full = canonical_target(&state.store, to).await?;
    let found = crate::server::resolve_name(&state.store, &full)
        .await
        .is_some();
    let named = full
        .strip_prefix("external:advisor/")
        .is_some_and(|n| !state.sessions.is_running(n));
    if found && !(named && !state.store.has_mail(&full).await?) {
        return Ok(());
    }
    let bare = address::bare(&full);
    let mut elsewhere = BTreeSet::new();
    for prefix in [format!("external:{bare}"), format!("agent:{bare}")] {
        elsewhere.extend(state.store.forwarded_projects_under(&prefix).await?);
    }
    elsewhere.remove(&state.project);
    if elsewhere.is_empty() {
        return Ok(());
    }
    let list: Vec<String> = elsewhere.iter().map(|p| format!("{bare}@{p}")).collect();
    Err(ApiError::not_found(if is_per_project(bare) {
        format!(
            "no {bare} listens on {}; an {bare} is per project: {}",
            state.project,
            list.join(", ")
        )
    } else {
        format!(
            "no {bare} on {}; did you mean {}?",
            state.project,
            list.join(" or ")
        )
    }))
}

/// A role every project has its own session of: another project's is a different session, never
/// a stand-in (br-d723). Named advisors are one session wherever they listen.
pub(crate) fn is_per_project(name: &str) -> bool {
    matches!(name, "aide" | "advisor")
}
