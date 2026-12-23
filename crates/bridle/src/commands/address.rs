//! `name@project` on the command line (docs/design/agent-addressing.md): it means `name` with
//! `--project project`. `send` leaves anything it can't place to the daemon, which routes it or
//! refuses it (crates/bridle-daemon/src/address.rs): a spawned agent's CLI can't read the machine
//! config. `ticket ask --to` and `--watcher` go to the daemon as typed, since there `--project`
//! picks the ticket's daemon, not the recipient's.

use bridle_api::address::{self, Known};
use bridle_api::discovery::bridle_home;

use crate::cli::{AgentAction, AgentArgs, Cli, Command};
use crate::error::CliError;

pub(super) fn apply(cli: &mut Cli) -> Result<(), CliError> {
    let (operand, is_send) = match &mut cli.command {
        // With --url the daemon is already chosen, and --project only picks the token. A lone
        // positional after --reply-to is the text.
        Command::Send(a)
            if cli.url.is_none()
                && !(a.reply_to.is_some() && a.text.is_none() && a.text_file.is_none()) =>
        {
            (&mut a.to, true)
        }
        Command::Messages(a) => (&mut a.for_, false),
        Command::Agent(AgentArgs {
            action: AgentAction::Status(a),
        }) => (&mut a.name, false),
        _ => return Ok(()),
    };
    let Some(raw) = operand.clone() else {
        return Ok(());
    };
    let typed = cli.project.as_deref().filter(|_| cli.project_flag);
    if let Some((name, project)) = resolve(&raw, typed, is_send, || Known::load(&bridle_home()))? {
        *operand = Some(name);
        cli.project = Some(project);
        cli.project_flag = true;
    }
    Ok(())
}

/// `Some((name, project))` when `raw` is `name@project`. `typed` is a typed `--project`.
fn resolve(
    raw: &str,
    typed: Option<&str>,
    is_send: bool,
    known: impl FnOnce() -> Known,
) -> Result<Option<(String, String)>, CliError> {
    let Some((name, at)) = address::split(raw) else {
        return Ok(None);
    };
    let known = known();
    let project = known.projects.contains(at);
    let machine = known.machines.contains(at);
    if is_send {
        if !project || machine {
            return Ok(None);
        }
    } else if !project && !known.projects.is_empty() {
        return Err(CliError::Usage(if machine {
            let bare = address::bare(name);
            format!("'{at}' is a machine, not a project: use `{bare}@<project>`")
        } else {
            address::no_project(at)
        }));
    }
    if let Some(typed) = typed
        && typed != at
    {
        return Err(CliError::Usage(format!(
            "`{raw}` names project '{at}' but --project says '{typed}': give one, or make them agree"
        )));
    }
    Ok(Some((name.to_string(), at.to_string())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Known {
        Known {
            projects: ["notes", "dalek-home", "twin"].map(String::from).into(),
            machines: ["vesta", "twin"].map(String::from).into(),
        }
    }

    fn run(raw: &str, typed: Option<&str>, send: bool) -> Result<Option<(String, String)>, String> {
        resolve(raw, typed, send, known).map_err(|e| e.to_string())
    }

    fn pair(n: &str, p: &str) -> Option<(String, String)> {
        Some((n.to_string(), p.to_string()))
    }

    #[test]
    fn name_at_project_is_the_name_on_that_project() {
        assert_eq!(
            run("advisor/finale@notes", None, true),
            Ok(pair("advisor/finale", "notes"))
        );
        assert_eq!(
            run("external:aide@notes", Some("notes"), true),
            Ok(pair("external:aide", "notes"))
        );
        assert_eq!(
            run("orchestrator@dalek-home", None, false),
            Ok(pair("orchestrator", "dalek-home"))
        );
        assert_eq!(run("aide", None, true), Ok(None));
    }

    #[test]
    fn send_leaves_machines_and_unknown_names_to_the_daemon() {
        for raw in ["aide@vesta", "aide@twin", "aide@nosuch"] {
            assert_eq!(run(raw, None, true), Ok(None), "{raw}");
        }
    }

    #[test]
    fn a_read_refuses_a_machine_or_an_unknown_name() {
        assert_eq!(
            run("external:aide@vesta", None, false).unwrap_err(),
            "'vesta' is a machine, not a project: use `aide@<project>`"
        );
        assert_eq!(
            run("aide@nosuch", None, false).unwrap_err(),
            "no project 'nosuch'; `bridle recipients` lists projects"
        );
        // A caller that knows no projects can't judge.
        assert_eq!(
            resolve("aide@notes", None, false, Known::default).map_err(|e| e.to_string()),
            Ok(pair("aide", "notes"))
        );
    }

    #[test]
    fn a_different_project_flag_is_an_error() {
        assert_eq!(
            run("aide@notes", Some("dalek-home"), true).unwrap_err(),
            "`aide@notes` names project 'notes' but --project says 'dalek-home': give one, or \
             make them agree"
        );
    }
}
