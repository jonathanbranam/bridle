//! The one address form, `name@project` (docs/design/agent-addressing.md): splitting a typed
//! address and telling what its suffix names. The CLI and the daemon share this.

use std::collections::BTreeSet;
use std::path::Path;

use crate::discovery;
use crate::machines::MachineMap;

/// `name@suffix` as typed; `None` for a bare name.
pub fn split(address: &str) -> Option<(&str, &str)> {
    address
        .rsplit_once('@')
        .filter(|(name, suffix)| !name.is_empty() && !suffix.is_empty())
}

/// A name without the `external:` or `agent:` bridle accepts but never needs.
pub fn bare(name: &str) -> &str {
    name.strip_prefix("external:")
        .or_else(|| name.strip_prefix("agent:"))
        .unwrap_or(name)
}

/// The refusal for a suffix that names neither a project nor a machine.
pub fn no_project(suffix: &str) -> String {
    format!("no project '{suffix}'; `bridle recipients` lists projects")
}

/// The project and machine names this caller knows of: the machine config and this machine's
/// daemon registry. Empty for a caller with neither (a spawned agent has its own bridle home).
#[derive(Debug, Default, Clone)]
pub struct Known {
    pub projects: BTreeSet<String>,
    pub machines: BTreeSet<String>,
}

impl Known {
    /// An unreadable machine config counts as none: the daemon says so where it matters.
    pub fn load(home: &Path) -> Self {
        let map = MachineMap::load(home).unwrap_or_default();
        let projects = discovery::list_registry()
            .into_iter()
            .map(|d| d.project)
            .chain(map.projects.into_keys())
            .collect();
        let machines = map.machines.into_keys().chain(map.machine.name).collect();
        Self { projects, machines }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_at_the_last_at_and_keeps_a_named_advisor_whole() {
        assert_eq!(
            split("advisor/finale@notes"),
            Some(("advisor/finale", "notes"))
        );
        assert_eq!(
            split("external:aide@vesta"),
            Some(("external:aide", "vesta"))
        );
        assert_eq!(split("aide"), None);
        assert_eq!(split("@notes"), None);
        assert_eq!(split("aide@"), None);
        assert_eq!(bare("external:advisor/x"), "advisor/x");
        assert_eq!(bare("agent:w1"), "w1");
        assert_eq!(
            no_project("nosuch"),
            "no project 'nosuch'; `bridle recipients` lists projects"
        );
    }
}
