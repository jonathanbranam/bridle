//! `bridle`: the CLI. A thin client of the daemon's API
//! (docs/design/agent-host/api.md), plus `serve`, which runs the daemon itself.

mod advisor;
mod arch_guard;
mod case_guard;
mod cli;
mod commands;
mod dev_site;
mod doctor;
mod error;
mod focus;
mod gateway;
mod goals;
mod home_project;
mod init;
mod kill_guard;
mod launchd;
mod link;
mod link_check;
mod mail_install;
mod migrate;
mod move_notice;
mod orchestrator;
mod pane;
mod preflight;
mod preflight_remote;
mod prime;
mod project;
mod project_drain;
mod project_mail;
mod project_setup;
mod project_start;
mod project_stop;
mod project_sync;
mod push_branch;
mod render;
mod review;
mod search_guard;
mod serve;
mod session;
mod sign;
mod spec_coverage;
mod spec_export;
mod spec_import;
mod specid;
mod stable;
mod stage_cmds;
mod stage_next;
use bridle_daemon::stages;
mod statusline;
mod stop_check;
mod systemd;
mod take_over;
mod ticket;
mod token_pair;
mod tools_only;
mod trace;
mod up;
mod vendor;

use std::process::ExitCode;

use clap::parser::ValueSource;
use clap::{CommandFactory, FromArgMatches};

use cli::Cli;

/// Who this process says it is from: the home project its session or agent was launched with,
/// else the checkout it is typed in. `--project` and `$BRIDLE_PROJECT` never change it
/// (docs/design/agent-addressing.md, "What a message carries").
fn state_sender_project() {
    let project = std::env::var(bridle_api::client::ENV_SENDER_PROJECT)
        .ok()
        .filter(|p| !p.is_empty())
        .or_else(|| project::from_cwd(&std::env::current_dir().ok()?));
    if let Some(p) = project {
        bridle_api::client::set_sender_project(p);
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let matches = Cli::command().get_matches();
    let mut cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    cli.project_flag = matches.value_source("project") == Some(ValueSource::CommandLine);
    state_sender_project();
    match commands::run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(e.exit_code())
        }
    }
}
