//! The current request's sender and the project it listens on (br-rvqg), for what records or
//! prints it away from the handler: thread entries, watchers and notices (br-xgrr,
//! docs/design/agent-addressing.md "Receipts and notices").

use bridle_api::address;

/// Prefix of a watcher that listens on another daemon: `remote:<principal>@<project>`.
pub(crate) const REMOTE_WATCHER: &str = "remote:";

#[derive(Debug, Clone)]
pub(crate) struct Sender {
    pub principal: String,
    pub project: Option<String>,
    /// This daemon's project.
    pub here: String,
    /// Whether this daemon can queue mail for `project`.
    pub forwardable: bool,
}

tokio::task_local! {
    pub(crate) static SENDER: Sender;
}

/// The project `who` listens on, when `who` is the request's sender or one of this daemon's own
/// agents inside a request.
pub(crate) fn project(who: &str) -> Option<String> {
    SENDER
        .try_with(|s| {
            if s.principal == who {
                s.project.clone()
            } else {
                (who.starts_with("agent:") && !who.contains('@')).then(|| s.here.clone())
            }
        })
        .ok()
        .flatten()
}

/// [`project`] when it is another one than this daemon's: what a thread entry records.
pub(crate) fn foreign(who: &str) -> Option<String> {
    let project = project(who)?;
    SENDER
        .try_with(|s| s.here != project)
        .is_ok_and(|other| other)
        .then_some(project)
}

/// How a notice names `who`.
pub(crate) fn address(who: &str) -> String {
    address::display(who, project(who).as_deref())
}

/// What `who` is recorded as when it becomes a watcher: an aide or advisor that listens on
/// another project is told there. The orchestrator is not: its mail follows its waiter.
pub(crate) fn watcher_id(who: &str) -> String {
    let session = who.strip_prefix("external:").is_some_and(|name| {
        !name.contains('@') && matches!(name.split('/').next(), Some("aide" | "advisor"))
    });
    match foreign(who) {
        Some(p) if session && SENDER.try_with(|s| s.forwardable).is_ok_and(|f| f) => {
            format!("{REMOTE_WATCHER}{who}@{p}")
        }
        _ => who.to_string(),
    }
}
