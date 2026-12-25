//! clap definitions for the `bridle` CLI. See docs/design/cli.md.

use std::net::SocketAddr;
use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};
use clap_complete::Shell;

#[derive(Debug, Parser)]
#[command(
    name = "bridle",
    version,
    about = "Run and coordinate Claude Code agents"
)]
pub struct Cli {
    /// Talk to the daemon at this URL (highest priority; see the discovery order in docs/design/agent-host/daemon.md).
    #[arg(long, global = true)]
    pub url: Option<String>,

    /// Select a daemon from the registry by project name.
    #[arg(long, global = true, env = "BRIDLE_PROJECT")]
    pub project: Option<String>,

    /// Whether `--project` was typed, not just inherited from `$BRIDLE_PROJECT`: only a typed one
    /// beats `$BRIDLE_URL` (br-5akm). Set by `main`.
    #[arg(skip)]
    pub project_flag: bool,

    /// Bearer token; see docs/design/agent-host/principals.md for how the CLI picks one when this is unset.
    #[arg(long, global = true)]
    pub token: Option<String>,

    /// Print the raw API response as compact JSON instead of a human table.
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// The daemon: run, stop, restart, set up and inspect it.
    Daemon(DaemonArgs),
    /// Agents: spawn, list, show, interrupt, stop, resume, renew, remove, read logs.
    Agent(AgentArgs),
    /// Claude Code hooks bridle installs (not for typing by hand).
    #[command(hide = true)]
    Hook(HookArgs),
    /// Run the daemon.
    #[command(hide = true)]
    Serve(ServeArgs),
    /// How bridle works: `bridle docs` lists topics, `bridle docs <topic>` prints one.
    Docs(DocsArgs),
    /// What happened in this project lately: features delivered, bugs, blocked work, incidents.
    Report(ReportArgs),
    /// Developer tools: a throwaway second site to click through the web UI on.
    Dev(DevArgs),
    /// Start this machine's orchestrator in a tmux pane tagged `@bridle=orchestrator` if none is
    /// running (idempotent; a boot hook runs it). `~/.bridle/no-autostart` makes it do nothing.
    Up(UpArgs),
    /// Run the gateway: the human web UI's API (`[gateway]` in ~/.bridle/config.toml).
    Gateway(GatewayArgs),
    /// Ask the daemon to shut down gracefully.
    #[command(hide = true)]
    StopDaemon,
    /// Restart the daemon in place once every agent is idle, then resume every agent that was running (orchestrator or human).
    #[command(hide = true)]
    Restart(RestartArgs),
    /// Check the project's setup (git, config, tools, gitignore) and say what to fix; exit 1 on a failure.
    #[command(hide = true)]
    Doctor(DoctorArgs),
    /// Scaffold `.bridle/config.toml` and `.gitignore` entries in a git repo; never overwrites.
    #[command(hide = true)]
    Init(InitArgs),
    /// Write or remove a macOS LaunchAgent that runs the daemon (never runs launchctl).
    #[command(hide = true)]
    Launchd(LaunchdArgs),
    /// Sign the installed binary with the local identity (macOS); `sign setup` creates it once.
    #[command(hide = true)]
    Sign(SignArgs),
    /// Write Linux systemd user units that run this machine's project daemons (never runs systemctl).
    #[command(hide = true)]
    Systemd(SystemdArgs),
    /// Reconstruct the tasks/edges/open_questions tables from the project's
    /// state branch alone (docs/design/storage.md, "Rebuild"): the
    /// migration path for a fresh clone with no `bridle.db`. Refuses if the
    /// database already has rows in any of those tables.
    #[command(hide = true)]
    Rebuild(RebuildArgs),
    /// List every running project daemon on this machine.
    #[command(hide = true)]
    Daemons,
    /// Daemon + agents summary.
    Status,
    /// The latest CI result on the integration branch (needs `[ci] github`).
    Ci,
    /// Spawn a new agent.
    #[command(hide = true)]
    Spawn(SpawnArgs),
    /// Old name of `agent list` (kept one release, hidden).
    #[command(hide = true)]
    Agents(AgentsArgs),
    /// Show one agent's detail.
    #[command(hide = true)]
    Show(ShowArgs),
    /// Send a message to an agent or the human inbox.
    ///
    /// Addresses are `<name>@<project>`: see docs/design/agent-addressing.md.
    Send(SendArgs),
    /// Messages addressed to me (the calling principal).
    Inbox(InboxArgs),
    /// Where a message has got to: queued, arrived or delivered.
    Message(MessageArgs),
    /// Who this session can message here and which other daemons it can reach.
    Recipients,
    /// Old name of `message list` (kept one release, hidden).
    #[command(hide = true)]
    Messages(MessagesArgs),
    /// Interrupt a running agent's turn.
    #[command(hide = true)]
    Interrupt(InterruptArgs),
    /// Stop an agent.
    #[command(hide = true)]
    Stop(StopArgs),
    /// Resume a stopped/exited/crashed/lost agent.
    #[command(hide = true)]
    Resume(ResumeArgs),
    /// Stop an agent and start its replacement fresh, in the same
    /// worktree/branch/role/model.
    #[command(hide = true)]
    Renew(RenewArgs),
    /// Remove an agent and its worktree.
    #[command(hide = true)]
    Rm(RmArgs),
    /// Readable rendering of an agent's transcript.
    #[command(hide = true)]
    Logs(LogsArgs),
    /// Block until the daemon decides a principal should wake.
    #[command(hide = true)]
    Wake(WakeArgs),
    /// The event log.
    Events(EventsArgs),
    /// Block until a task changes state (or reaches one), or a message arrives.
    Wait(WaitArgs),
    /// Usage and cost summary.
    Usage(UsageArgs),
    /// Static checks on what bridle injects into agent context.
    #[command(hide = true)]
    Cost(CostArgs),
    /// Documents under review: the daemon wakes a document's agent when the human's comments
    /// have been still for a few minutes.
    Review(ReviewArgs),
    /// Interactive terminal UI: agents list and live event tail.
    Tui,
    /// The budget governor: windows, thresholds and state; `hold`/`release`
    /// idle the account for the human.
    #[command(hide = true)]
    Budget(BudgetArgs),
    /// Token management.
    Token(TokenArgs),
    /// Scheduled messages: add/list/rm. The daemon sends the message to the target at the time
    /// (once or on a cron). An agent schedules to itself; the human to anyone.
    Schedule(ScheduleArgs),
    /// Old name of `ticket` for the row commands (kept one release, hidden): same behaviour and
    /// `--json` output, so scripts keep working.
    #[command(hide = true)]
    Task(RowArgs),
    /// A task's declared impact: the spec ids and files it will touch
    /// (docs/design/impact-and-conflicts.md).
    #[command(hide = true)]
    Impact(ImpactArgs),
    /// Does a task's or agent's branch (or `--branch B`) merge cleanly into the integration branch; exits 1 if not.
    Probe(ProbeArgs),
    /// Merge a task's branch into the integration branch after the check passes.
    #[command(hide = true)]
    Land(LandArgs),
    /// Push the integration branch to origin (human, orchestrator, managers). A rejected push is
    /// recorded as a `push.failed` event and messaged to the orchestrator and the human; exits 1.
    Push,
    /// Push your own `bridle/<name>` branch to origin (workers; ticket t7ya). Run from your
    /// worktree. Never forces; refuses options, refspecs, any other branch and the integration branch.
    PushBranch(PushBranchArgs),
    /// Conflicts opened by `impact check`: list and resolve
    /// (docs/design/impact-and-conflicts.md).
    #[command(hide = true)]
    Conflict(ConflictArgs),
    /// Ports for dev servers: allocate, release, list (docs/design/worktrees-and-ports.md).
    Port(PortArgs),
    /// Ask a question against a task: blocks it from being ready until
    /// answered (docs/design/coordination.md, "Questions do not stop work").
    #[command(hide = true)]
    Ask(AskArgs),
    /// Answer a task's open question, clearing the block `ask` set.
    #[command(hide = true)]
    Answer(AnswerArgs),
    /// Claim a ready task for the calling principal: `planned` -> `claimed`.
    #[command(hide = true)]
    Claim(ClaimArgs),
    /// Release the calling principal's own claim: `claimed` -> `planned`.
    #[command(hide = true)]
    Release(ReleaseArgs),
    /// The highest queue tier with a startable task: planned, deps met, no
    /// open question, unclaimed (roles-and-lifecycle.md, "the queue"). A
    /// task outside the queue is backlog and never shown here.
    #[command(hide = true)]
    Ready(ReadyArgs),
    /// The queue: claimed tasks with their worker, then the tiers in rank
    /// order (roles-and-lifecycle.md, "the queue"). Read-only; `queue set`/
    /// `queue add-tier` edit it, PM (or human) only.
    Queue(QueueArgs),
    /// Claude Code's statusLine command: reads its JSON on stdin and prints a
    /// line back. Never fails or blocks: see docs/design/usage-and-budget.md
    /// ("Where bridle can see usage"). Adds bridle's counts when
    /// ~/.bridle/statusline.token holds a token (setup: docs/design/cli.md).
    #[command(hide = true)]
    Statusline,
    /// Claude Code's Stop hook for the worker role (docs/design/
    /// coordination.md, docs/spikes/05-stop-hook-findings.md): reads its
    /// JSON on stdin and blocks the stop if the calling principal has a
    /// claimed task with no thread entry since claiming it. Never fails: any
    /// error of bridle's own allows the stop rather than trapping the agent.
    #[command(hide = true)]
    StopCheck,
    /// Claude Code's PreToolUse hook: reads the hook JSON on stdin and denies
    /// an Edit/Write/MultiEdit/NotebookEdit under `design/architecture/`
    /// unless the calling worker has claimed an `arch-revision` task. Never
    /// fails: any error of bridle's own allows.
    #[command(hide = true)]
    ArchGuard,
    /// Claude Code's PreToolUse hook for Bash: refuses killing by name that the
    /// `pkill`/`killall` deny rules can't match (`pgrep ... | xargs kill`,
    /// `kill $(pgrep ...)`, `pkill` inside a compound command). Never fails.
    #[command(hide = true)]
    KillGuard,
    /// Claude Code's PreToolUse hook for Bash: refuses searching the whole disk or home
    /// folder (`find /`, `find ~`, `mdfind`, `locate`, `grep -r ~`). Never fails.
    #[command(hide = true)]
    SearchGuard,
    /// Claude Code's PreToolUse hook for Write/Edit/NotebookEdit: refuses creating a path that
    /// collides case-insensitively with an existing sibling. Never fails.
    #[command(hide = true)]
    CaseGuard,
    /// Fails (exit 1) when any two git-tracked paths collide case-insensitively
    /// (`timelog.ts` and `TimeLog.tsx`). Run it from a project's check command.
    CaseCheck,
    /// Claude Code's Stop hook for the interactive sessions: once per reply, asks the agent to
    /// link task and ticket IDs it named without a link. Never blocks twice; any error allows.
    #[command(hide = true)]
    LinkCheck,
    /// Claude Code's Stop hook for the interactive sessions: once per turn, reminds a session
    /// that ends it with no `bridle agent wake` open. Never blocks twice; any error allows.
    #[command(hide = true)]
    WaiterCheck,
    /// The orchestrator's supervision hooks (docs/design/agent-host/orchestrator-supervision.md).
    Orchestrator(OrchestratorArgs),
    /// Print the bridle UI link for a ticket ID, a document path or a spec ID; nothing when no
    /// `[gateway] public_url` is configured.
    Link(LinkArgs),
    /// Focus hours (ticket cvaq): the human's `[[focus]]` periods in `~/.bridle/config.toml`.
    Focus(FocusArgs),
    /// Wait for something the orchestrator should act on, print it and exit 0 (`nothing` after
    /// 6900 s (115 min) of quiet). Run it in the background; run it again after each exit
    /// (orchestrator-supervision.md, section 5). `external:orchestrator` only.
    #[command(hide = true)]
    WaitForWake(WaitForWakeArgs),
    /// Email bridge (docs/design/mail.md). Runs as `external:mail`: `BRIDLE_AS=mail` or `--token`.
    Mail(MailArgs),
    /// Every agent's handover note, kept as a record and signalled the same way for all
    /// (orchestrator-supervision.md, section 7).
    #[command(hide = true)]
    Handover(HandoverArgs),
    /// Print a fresh session's opening context for a role: the role prompt,
    /// current state and startup steps.
    #[command(hide = true)]
    Prime(PrimeArgs),
    /// Layer resolution over the workflow rules (docs/design/workflow-layers.md):
    /// which layer wins each rule id, and what a project changes.
    #[command(hide = true)]
    Rules(RulesArgs),
    /// Renders the resolved workflow layers into what Claude Code reads:
    /// CLAUDE.md's managed block, .claude/skills, .claude/agents and
    /// .claude/settings.json's hooks (docs/design/workflow-layers.md,
    /// "Rendering into what the agent harness reads"). Local, like `rules
    /// explain`/`diff` — no daemon call.
    #[command(hide = true)]
    Sync,
    /// Refresh the workflow `bridle daemon init` vendored into `.bridle/workflow/` (never automatic).
    #[command(subcommand)]
    Workflow(WorkflowAction),
    /// Validate capability spec files (docs/design/specs.md) and print each
    /// diagnostic as file:line:col: message. Local, like `rules` — no daemon call.
    #[command(hide = true)]
    Spec(SpecArgs),
    /// Goals (docs/design/goals-tier.md). Local — no daemon call.
    #[command(hide = true)]
    Goals(GoalsArgs),
    /// Tickets: the files under docs/tickets/ and their rows (create/show/edit/list/plan/claim/
    /// drop/done/reopen/summary/...). `ready` changes state `pending` -> `open`, `plan` `open` ->
    /// `planned`. See docs/design/cli.md, docs/design/storage.md and docs/design/coordination.md.
    Ticket(TicketArgs),
    /// Architecture-tier elements (docs/design/architecture-tier.md). Local, no daemon call.
    #[command(hide = true)]
    Arch(ArchArgs),
    /// Exploration findings docs (docs/design/explorations.md). Local, no daemon call.
    #[command(hide = true)]
    Explore(ExploreArgs),
    /// Tag the current tmux pane with the @bridle option (orchestrator panes use this).
    /// Local, no daemon call.
    Pane(PaneArgs),
    /// Machine-scope settings for this clone (hw6c).
    Machine(MachineArgs),
    /// A project's placement: take it over, and the `[projects]` list of ~/.bridle/config.toml
    /// across machines (2wnn, 53gy). `bridle project` and `bridle projects` are the same group.
    #[command(alias = "project")]
    Projects(ProjectsArgs),
    /// Start the orchestrator or advisor session: `claude` with the role's settings, names and
    /// opening prompt, from any directory (replaces scripts/claude-orchestrator and -advisor).
    Session(SessionArgs),
    /// Start an advisor in a new tmux pane (ticket ervd); orchestrator and human only.
    Advisor(AdvisorArgs),
    /// Trace links from goals down to scenarios (docs/design/traceability.md). Local, no daemon call.
    #[command(hide = true)]
    Trace(TraceArgs),
    /// Print shell completions (zsh, bash, fish, elvish, or powershell); install once with `bridle completions <shell> > <dest>`.
    Completions(CompletionsArgs),
    /// Apply the project migrations this bridle ships that the project hasn't had yet (docs/design/migrations.md). `bridle serve` also runs them at start-up unless `[migrations] auto = false`.
    Migrate(MigrateArgs),
}

#[derive(Debug, Args)]
pub struct DaemonArgs {
    #[command(subcommand)]
    pub action: DaemonAction,
}

#[derive(Debug, Subcommand)]
pub enum DaemonAction {
    /// Run the daemon.
    Serve(ServeArgs),
    /// Ask the daemon to shut down gracefully.
    Stop,
    /// Restart the daemon in place once every agent is idle, then resume every agent that was running.
    Restart(RestartArgs),
    /// Check the project's setup and say what to fix; exit 1 on a failure.
    Doctor(DoctorArgs),
    /// Scaffold `.bridle/config.toml` and `.gitignore` entries in a git repo; never overwrites.
    Init(InitArgs),
    /// Write or remove a macOS LaunchAgent that runs the daemon.
    Launchd(LaunchdArgs),
    /// Write Linux systemd user units that run this machine's project daemons.
    Systemd(SystemdArgs),
    /// Reconstruct the tasks/edges/open_questions tables from the state branch alone.
    Rebuild(RebuildArgs),
    /// List every running project daemon on this machine.
    List,
}

#[derive(Debug, Args)]
pub struct AgentArgs {
    #[command(subcommand)]
    pub action: AgentAction,
}

#[derive(Debug, Subcommand)]
pub enum AgentAction {
    /// Spawn a new agent.
    Spawn(Box<SpawnArgs>),
    /// List agents.
    List(AgentsArgs),
    /// Show one agent's detail.
    Show(ShowArgs),
    /// What state an agent or session is in, and why; no name means all of them.
    Status(AgentStatusArgs),
    /// Interrupt a running agent's turn.
    Interrupt(InterruptArgs),
    /// Stop an agent.
    Stop(StopArgs),
    /// Resume a stopped/exited/crashed/lost agent.
    Resume(ResumeArgs),
    /// Stop an agent and start its replacement fresh.
    Renew(RenewArgs),
    /// Remove an agent and its worktree.
    Rm(RmArgs),
    /// Readable rendering of an agent's transcript.
    Logs(LogsArgs),
    /// Block until the daemon decides a principal should wake (exit 4 on timeout).
    Wake(WakeArgs),
}

#[derive(Debug, Args)]
pub struct HookArgs {
    #[command(subcommand)]
    pub action: HookAction,
}

#[derive(Debug, Subcommand)]
pub enum HookAction {
    /// Claude Code's statusLine command.
    Statusline,
    /// Claude Code's Stop hook for the worker role.
    StopCheck,
    /// Claude Code's PreToolUse hook guarding `design/architecture/`.
    ArchGuard,
    /// Claude Code's PreToolUse hook refusing kill-by-name in Bash.
    KillGuard,
    /// Claude Code's PreToolUse hook refusing whole-disk searches in Bash.
    SearchGuard,
    /// Claude Code's PreToolUse hook refusing case-colliding file paths.
    CaseGuard,
    /// Claude Code's Stop hook reminding once to link ticket IDs.
    LinkCheck,
    /// Claude Code's Stop hook reminding a session to keep a waiter open.
    WaiterCheck,
}

#[derive(Debug, Subcommand)]
pub enum UsageSub {
    /// Static checks on what bridle injects into agent context.
    Cost(CostArgs),
    /// The budget governor: windows, thresholds and state.
    Budget(BudgetArgs),
}

#[derive(Debug, Args)]
pub struct TraceArgs {
    #[command(subcommand)]
    pub action: TraceAction,
    /// The goals directory (default `design/goals`).
    #[arg(
        long,
        value_name = "DIR",
        default_value = "design/goals",
        global = true
    )]
    pub goals: PathBuf,
    /// The architecture directory (default `design/architecture`).
    #[arg(
        long,
        value_name = "DIR",
        default_value = "design/architecture",
        global = true
    )]
    pub arch: PathBuf,
    /// The specs directory (default `design/specs`).
    #[arg(
        long,
        value_name = "DIR",
        default_value = "design/specs",
        global = true
    )]
    pub specs: PathBuf,
}

#[derive(Debug, Subcommand)]
pub enum TraceAction {
    /// Everything that depends on an element, transitively.
    Down { id: String },
    /// Everything an element rests on, up to the goals.
    Up { id: String },
    /// Requirements that trace to nothing (a warning: exit 0).
    Orphans,
    /// Links whose recorded hash differs from upstream's current one (exit 1 if any).
    Suspect,
    /// Rewrite a requirement's link hashes to the upstream elements' current ones.
    Confirm { id: String },
}

#[derive(Debug, Args)]
pub struct ExploreArgs {
    #[command(subcommand)]
    pub action: ExploreAction,
}

#[derive(Debug, Subcommand)]
pub enum ExploreAction {
    /// Check findings frontmatter; exits non-zero on any error.
    Check(ExploreCheckArgs),
    /// Scaffold design/explore/<id>/findings.md with status open.
    New(ExploreIdArgs),
    /// Set the findings doc's status to concluded.
    Conclude(ExploreIdArgs),
    /// Set the findings doc's status to abandoned.
    Abandon(ExploreIdArgs),
}

#[derive(Debug, Args)]
pub struct ExploreCheckArgs {
    /// Findings files, or directories searched recursively for `*.md`
    /// (default `design/explore`).
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Args)]
pub struct ExploreIdArgs {
    /// The exploration's task id; its doc is design/explore/<id>/findings.md.
    pub id: String,
}

#[derive(Debug, Args)]
pub struct TicketArgs {
    #[command(subcommand)]
    pub action: TicketAction,
}

#[derive(Debug, Subcommand)]
pub enum TicketAction {
    /// Mint docs/tickets/open/<slug>-<id>.md with a fresh ID and print its path.
    New(TicketNewArgs),
    /// Mark a ticket ready for work (its row `pending` -> `open`); bugs, fixes and self-evident tickets without asking the human (rule `ready-without-asking`). Refuses an empty ask or a ticket not committed on the local main.
    Ready(TicketReadyArgs),
    /// Stamp `resolved:` and move an open ticket to docs/tickets/resolved/ (no commit, no task change).
    Resolve(TicketResolveArgs),
    /// Set one frontmatter field (title, kind, theme, parent, repos, changes, specs, blocked_by, related; the old names needs and see still work); list fields take comma-separated values.
    Set(TicketSetArgs),
    /// Add or remove a link: `blocked-by`, `parent` and `related` edit the frontmatter (no commit; the daemon indexes it); `duplicates` and `supersedes` are edges recorded on the daemon (`<id>` duplicates / supersedes `<other>`).
    Link(TicketLinkArgs),
    /// Check every ticket's frontmatter, IDs, blocked_by/related and [[links]]; exits 1 listing the problems.
    Check(TicketCheckArgs),
    /// File an open task on the project's daemon for its project manager to triage (any principal with a token; no ticket file).
    Submit(TicketSubmitArgs),
    /// Add a comment to a ticket's thread (no question/answer semantics, doesn't affect readiness).
    #[command(alias = "note")]
    Comment(TicketCommentArgs),
    /// Ask a question on a ticket: its thread gets the question and the ticket is not ready until it is answered.
    Ask(TicketAskArgs),
    /// Answer the open question on a ticket.
    Answer(TicketAnswerArgs),
    /// Print the ticket file, then its thread (and the threads of older tasks made from it).
    Show(TicketShowArgs),
    /// Print the next unblocked stage of a version 2 ticket: its instructions, template, output path and the files it depends on.
    Next(TicketNextArgs),
    /// Mark a stage of a version 2 ticket written (checks its file or proposal section); releases the writer's claim.
    StageDone(TicketStageArgs),
    /// Sign a stage that waits for the human's signature; recorded with who ran it and when (human via <agent> when an agent does).
    Approve(TicketApproveArgs),
    /// Send a stage back for changes: it becomes unwritten and unclaimed, the text goes on the thread.
    Changes(TicketChangesArgs),
    /// Put a stage back for bridle (unwritten, unclaimed), e.g. after it failed or timed out.
    Restage(TicketStageArgs),
    #[command(flatten)]
    Row(TicketRowAction),
}

/// The ticket forms of the row commands `bridle task` also has. They share the task
/// handlers (commands/mod.rs `normalize` turns each into its `RowAction`), so the two can't drift.
#[derive(Debug, Subcommand)]
pub enum TicketRowAction {
    /// Change a ticket's title or body (not its state).
    Edit(RowEditArgs),
    /// List every ticket: id, title, kind, state.
    List(RowListArgs),
    /// Mark a ticket ready to build: `open` -> `planned`.
    Plan(RowPlanArgs),
    /// Change a ticket's priority (critical, urgent, high, normal, low); recorded in its thread and as an event.
    Priority(RowPriorityArgs),
    /// Change a ticket's kind; only while it is `open`. Recorded in its thread and as an event.
    Kind(RowKindArgs),
    /// Drop a ticket (requires a reason, recorded in its thread).
    Drop(RowDropArgs),
    /// Mark a ticket integrated (merged), recording the merge commit in its thread.
    Done(RowDoneArgs),
    /// Record how a ticket was implemented (replaces an earlier summary).
    Summary(RowSummaryArgs),
    /// Bring a dropped or integrated ticket back.
    Reopen(RowReopenArgs),
    /// Pause a planned ticket: not claimable or startable until unheld (reason required).
    Hold(RowHoldArgs),
    /// Un-pause a held ticket: `held` -> `planned`.
    Unhold(RowUnholdArgs),
    /// Mark a claimed or planned ticket built: finished on a branch, waiting to land.
    Built(RowBuiltArgs),
    /// Send a built ticket back for rework: `built` -> `planned`, keeping its branch.
    SendBack(RowSendBackArgs),
    /// Mark a ticket 'hot fix urgent override': the only way to skip its settle period
    /// (recorded in its thread).
    HotFixUrgentOverride(RowHotFixArgs),
    /// Start watching a ticket as the calling principal (recorded in its thread).
    Watch(RowWatchArgs),
    /// Stop watching a ticket as the calling principal.
    Unwatch(RowWatchArgs),
    /// Search for tickets by words in title, body, or summary.
    Search(RowSearchArgs),
    /// Claim a ready ticket for the calling principal.
    Claim(ClaimArgs),
    /// Release the calling principal's own claim.
    Release(ReleaseArgs),
    /// The queue: claimed tickets, then the tiers in rank order.
    Queue(QueueArgs),
    /// Merge a ticket's branch into the integration branch after the check passes.
    Land(LandArgs),
    /// Conflicts opened by `impact check`: list and resolve.
    Conflict(ConflictArgs),
    /// A ticket's declared impact: the spec ids and files it will touch.
    Impact(ImpactArgs),
}

impl From<TicketRowAction> for RowAction {
    fn from(a: TicketRowAction) -> Self {
        use TicketRowAction as R;
        match a {
            R::Edit(a) => Self::Edit(a),
            R::List(a) => Self::List(a),
            R::Plan(a) => Self::Plan(a),
            R::Priority(a) => Self::Priority(a),
            R::Kind(a) => Self::Kind(a),
            R::Drop(a) => Self::Drop(a),
            R::Done(a) => Self::Done(a),
            R::Summary(a) => Self::Summary(a),
            R::Reopen(a) => Self::Reopen(a),
            R::Hold(a) => Self::Hold(a),
            R::Unhold(a) => Self::Unhold(a),
            R::Built(a) => Self::Built(a),
            R::SendBack(a) => Self::SendBack(a),
            R::HotFixUrgentOverride(a) => Self::HotFixUrgentOverride(a),
            R::Watch(a) => Self::Watch(a),
            R::Unwatch(a) => Self::Unwatch(a),
            R::Search(a) => Self::Search(a),
            R::Claim(a) => Self::Claim(a),
            R::Release(a) => Self::Release(a),
            R::Queue(a) => Self::Queue(a),
            R::Land(a) => Self::Land(a),
            R::Conflict(a) => Self::Conflict(a),
            R::Impact(a) => Self::Impact(a),
        }
    }
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("text_source").args(["text", "text_file"])))]
pub struct TicketCommentArgs {
    pub id: String,
    pub text: Option<String>,
    /// Read the comment text from a file (or `-` for stdin).
    #[arg(long)]
    pub text_file: Option<PathBuf>,
    /// Also send this agent a short message naming the ticket (same as
    /// `bridle send <agent> --task <id>`).
    #[arg(long, value_name = "AGENT")]
    pub notify: Option<String>,
    /// Record the comment as the human's words, relayed by you ("human via <you>"). Only an
    /// advisor, aide, orchestrator or product manager may.
    #[arg(long, conflicts_with = "notify")]
    pub for_human: bool,
}

#[derive(Debug, Args)]
pub struct TicketAskArgs {
    pub id: String,
    pub text: String,
    /// Who to notify: an agent, `role:NAME`, `external:NAME` or `human`, optionally
    /// `@<project>`. Default: your spawner (an agent) or the human.
    #[arg(long)]
    pub to: Option<String>,
}

#[derive(Debug, Args)]
pub struct TicketAnswerArgs {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Args)]
pub struct TicketNextArgs {
    pub id: String,
    /// Also print the human's comments on the ticket since the stage was last written (for a redo).
    #[arg(long)]
    pub comments: bool,
}

#[derive(Debug, Args)]
pub struct TicketShowArgs {
    pub id: String,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("body_source").args(["body", "body_file"])))]
pub struct TicketSubmitArgs {
    pub title: String,
    #[arg(short = 'k', long, value_enum)]
    pub kind: TicketKindArg,
    #[arg(long)]
    pub body: Option<String>,
    /// Read the body from a file (or `-` for stdin).
    #[arg(long)]
    pub body_file: Option<PathBuf>,
    /// Who watches the ticket in your place (e.g. `aide`, or `aide@<project>` for another
    /// project's), on the daemon it is filed on.
    #[arg(long)]
    pub watcher: Option<String>,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("body_source").args(["body", "body_file"])))]
pub struct TicketNewArgs {
    /// Required unless --from-task (then the task's title).
    #[arg(required_unless_present = "from_task")]
    pub title: Option<String>,
    /// Make the ticket from this task, with the task's ID (a fresh ID, linked both ways, when the
    /// task's ID has a character the ticket alphabet lacks); title and kind default to the task's.
    #[arg(long)]
    pub from_task: Option<String>,
    /// Repos the ticket concerns, comma-separated (default: the project name).
    #[arg(long, value_delimiter = ',')]
    pub repos: Vec<String>,
    /// Ticket ids this one is blocked by, comma-separated.
    #[arg(long, alias = "needs", value_delimiter = ',')]
    pub blocked_by: Vec<String>,
    /// Related ticket ids, comma-separated.
    #[arg(long, alias = "see", value_delimiter = ',')]
    pub related: Vec<String>,
    /// The ticket's theme: a slug (lowercase letters, digits, hyphens).
    #[arg(long)]
    pub theme: Option<String>,
    /// A short name for the file, `<slug>-<id>.md`: lowercase letters, digits, hyphens, at most 24
    /// characters. Default: the title before its first `:`, else its first 3 words.
    #[arg(long)]
    pub slug: Option<String>,
    /// The ticket's kind, and its task's: there is no default.
    #[arg(short = 'k', long, value_enum, required_unless_present = "from_task")]
    pub kind: Option<TicketKindArg>,
    /// Text for the ticket's "The ask" section.
    #[arg(long)]
    pub body: Option<String>,
    /// Read the ask from a file (or `-` for stdin).
    #[arg(long)]
    pub body_file: Option<PathBuf>,
    /// A to-do for the human: the row is created planned and claimed by them, with one inbox
    /// message pointing at it. Put `[at restart]` or `[at next reboot]` in the title when it
    /// must wait for one.
    #[arg(long, conflicts_with = "from_task")]
    pub for_human: bool,
    /// How soon it's wanted; ranks the human's to-dos (default normal). With --for-human.
    #[arg(long, value_enum, ignore_case = true, requires = "for_human")]
    pub priority: Option<TicketPriorityArg>,
    /// Ticket version: 1 (default) or 2 (a ticket with stages, br-tj7q).
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u8).range(1..=2))]
    pub version: u8,
    /// Stages after the proposal (design, specs, tasks), comma-separated. With --version 2.
    #[arg(long, value_delimiter = ',')]
    pub stages: Vec<String>,
    /// Stages that need the human's signature, comma-separated. With --version 2.
    #[arg(long, value_delimiter = ',')]
    pub review: Vec<String>,
    /// Claim the new ticket for yourself, the writer of its proposal. With --version 2.
    #[arg(long)]
    pub claim: bool,
    /// Who watches the ticket in your place (e.g. `aide`, or `aide@<project>`).
    #[arg(long, conflicts_with = "from_task")]
    pub watcher: Option<String>,
}

#[derive(Debug, Args)]
pub struct TicketStageArgs {
    pub id: String,
    /// proposal, design, specs or tasks.
    pub stage: String,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("comment_source").args(["comment", "comment_file"])))]
pub struct TicketApproveArgs {
    pub id: String,
    /// proposal, design, specs or tasks.
    pub stage: String,
    /// The human's words with the signature. Run by an advisor, aide, orchestrator or product
    /// manager it is recorded as "human via <you>" and reaches the next writers (`ticket next --comments`).
    #[arg(long)]
    pub comment: Option<String>,
    /// Read the comment from a file (or `-` for stdin).
    #[arg(long)]
    pub comment_file: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct TicketChangesArgs {
    pub id: String,
    pub stage: String,
    /// What to change; the next writer reads it on the thread.
    pub text: Option<String>,
}

#[derive(Debug, Args)]
pub struct TicketReadyArgs {
    pub id: String,
}

#[derive(Debug, Args)]
pub struct TicketResolveArgs {
    pub id: String,
}

#[derive(Debug, Args)]
pub struct TicketSetArgs {
    pub id: String,
    pub field: String,
    /// The new value; for a list field, comma-separated (empty clears it).
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub enum LinkKind {
    BlockedBy,
    Parent,
    Related,
    Duplicates,
    Supersedes,
}

#[derive(Debug, Args)]
pub struct TicketLinkArgs {
    pub id: String,
    #[arg(value_enum)]
    pub kind: LinkKind,
    /// The other ticket: the blocker, the parent, the related ticket, or the one duplicated or superseded.
    pub other: String,
    /// Remove the link instead of adding it.
    #[arg(long)]
    pub rm: bool,
}

#[derive(Debug, Args)]
pub struct TicketCheckArgs {
    /// Print nothing when everything is fine.
    #[arg(long)]
    pub quiet: bool,
}

#[derive(Debug, Args)]
pub struct GoalsArgs {
    #[command(subcommand)]
    pub action: GoalsAction,
}

#[derive(Debug, Subcommand)]
pub enum GoalsAction {
    /// List goals with id, firmness, priority, stance and title; exits 1 on parse errors.
    List(GoalsListArgs),
    /// Propose a change to a goal's firmness, priority, or stance.
    Propose(GoalsProposeProposeArgs),
}

#[derive(Debug, Args)]
pub struct GoalsListArgs {
    /// The goals directory, searched recursively for `*.md` (default `design/goals`).
    #[arg(long, value_name = "DIR", default_value = "design/goals")]
    pub root: PathBuf,
    /// Only goals with this priority (now, next, later, someday).
    #[arg(long, value_name = "P")]
    pub priority: Option<String>,
    /// Only goals with this stance (build, keep-open, unaddressed).
    #[arg(long, value_name = "S")]
    pub stance: Option<String>,
}

#[derive(Debug, Args)]
pub struct GoalsProposeProposeArgs {
    /// The goal id (e.g., g-01).
    pub goal_id: String,
    /// The change to propose: firmness=firm|priority=now|stance=build (repeatable).
    #[arg(long, value_name = "KEY=VALUE")]
    pub change: Vec<String>,
    /// Why this change is proposed.
    #[arg(long)]
    pub why: String,
    /// The goals directory (default `design/goals`).
    #[arg(long, value_name = "DIR", default_value = "design/goals")]
    pub goals_root: PathBuf,
}

#[derive(Debug, Args)]
pub struct ArchArgs {
    #[command(subcommand)]
    pub action: ArchAction,
}

#[derive(Debug, Subcommand)]
pub enum ArchAction {
    /// List the elements (id, invariant flag, title); exits non-zero, printing
    /// diagnostics, on a missing or duplicate id.
    List(ArchListArgs),
    /// Propose a change to the architecture.
    Propose(ArchProposeArgs),
}

#[derive(Debug, Args)]
pub struct ArchListArgs {
    /// Only elements marked `invariant`.
    #[arg(long)]
    pub invariants: bool,
    /// The architecture directory, searched recursively for `*.md` (default
    /// `design/architecture`, relative to the current directory).
    #[arg(long, value_name = "DIR", default_value = "design/architecture")]
    pub root: PathBuf,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("arg_source").args(["argument", "argument_file"])))]
pub struct ArchProposeArgs {
    /// The title of the proposal.
    #[arg(long)]
    pub title: String,
    /// The proposal text.
    #[arg(long)]
    pub argument: Option<String>,
    /// Read the proposal from a file (or `-` for stdin).
    #[arg(long)]
    pub argument_file: Option<PathBuf>,
    /// The architecture directory (default `design/architecture`).
    #[arg(long, value_name = "DIR", default_value = "design/architecture")]
    pub arch_root: PathBuf,
}

#[derive(Debug, Args)]
pub struct SpecArgs {
    #[command(subcommand)]
    pub action: SpecAction,
}

#[derive(Debug, Subcommand)]
pub enum SpecAction {
    /// Parse spec files and report diagnostics; exits non-zero on any error.
    Check(SpecCheckArgs),
    /// Write a stable id into every requirement and scenario heading that lacks one.
    Id(SpecIdArgs),
    /// Export the specs for test runners; refuses (printing the diagnostics)
    /// when any spec has errors.
    Export(SpecExportArgs),
    /// Migrate another spec system's files into `design/specs`.
    Import(SpecImportArgs),
    /// List executable scenarios whose id does not appear in test sources.
    Coverage(SpecCoverageArgs),
}

#[derive(Debug, Args)]
pub struct SpecImportArgs {
    #[command(subcommand)]
    pub source: SpecImportSource,
}

#[derive(Debug, Subcommand)]
pub enum SpecImportSource {
    /// Move `<from>/<capability>/spec.md` to `<to>/<capability>.md` and assign ids.
    Openspec(SpecImportOpenspecArgs),
}

#[derive(Debug, Args)]
pub struct SpecImportOpenspecArgs {
    /// The OpenSpec specs directory (default `openspec/specs`).
    #[arg(long, value_name = "DIR", default_value = "openspec/specs")]
    pub from: PathBuf,
    /// The bridle specs directory (default `design/specs`); its `.ids` is the id ledger.
    #[arg(long, value_name = "DIR", default_value = "design/specs")]
    pub to: PathBuf,
    /// Print what would change; write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum SpecFormatArg {
    /// One `.feature` per capability, executable scenarios only.
    Gherkin,
    /// The whole AST, every scenario, as one document.
    Json,
}

#[derive(Debug, Args)]
pub struct SpecExportArgs {
    #[arg(long, value_enum)]
    pub format: SpecFormatArg,
    /// Write files here. Default: gherkin goes to `.bridle/cache/features/`
    /// (gitignored), json to stdout.
    #[arg(long, value_name = "DIR")]
    pub out: Option<PathBuf>,
    /// Spec files, or directories searched recursively for `*.md`. Default:
    /// the `--root` directory.
    pub paths: Vec<PathBuf>,
    /// The specs directory used when no paths are given (default
    /// `design/specs`, relative to the current directory).
    #[arg(long, value_name = "DIR")]
    pub root: Option<PathBuf>,
    /// Export only this scenario (`s-xxxx`), or all of a requirement's
    /// scenarios (`r-xxxx`). Repeatable. A requirement is kept only if one of
    /// its scenarios is selected.
    #[arg(long, value_name = "ID")]
    pub scenario: Vec<String>,
    /// Export only the scenarios in this task's declared impact (its modify,
    /// add-under and remove ids); exits 1 if the task declares none. Needs the
    /// daemon.
    #[arg(long, value_name = "TASK")]
    pub task: Option<String>,
}

#[derive(Debug, Args)]
pub struct SpecCheckArgs {
    /// Spec files, or directories searched recursively for `*.md`. Default:
    /// the `--root` directory.
    pub paths: Vec<PathBuf>,
    /// The specs directory checked when no paths are given (default
    /// `design/specs`, relative to the current directory), e.g.
    /// `openspec/specs` for a project not yet migrated.
    #[arg(long, value_name = "DIR")]
    pub root: Option<PathBuf>,
    /// Make a requirement without an id an error rather than a warning.
    #[arg(long)]
    pub require_ids: bool,
}

#[derive(Debug, Args)]
pub struct PrimeArgs {
    #[arg(value_enum)]
    pub role: PrimeRoleArg,
    /// Component to scope to (repeatable); worker/planner only. Defaults to `BRIDLE_COMPONENTS`.
    #[arg(long = "component", value_name = "ID")]
    pub components: Vec<String>,
    /// The task being worked; worker only. Its kind can add to the prime (an `explore`
    /// task gets the exploring agent's paragraph).
    #[arg(long, value_name = "ID")]
    pub task: Option<String>,
    /// Print only the role's `[startup.<role>]` command output (the aide session's SessionStart
    /// hook runs this); nothing when the role has none.
    #[arg(long)]
    pub startup_only: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "lower")]
pub enum PrimeRoleArg {
    Orchestrator,
    Advisor,
    Aide,
    Worker,
    Planner,
    Prototyper,
    Designer,
    #[value(name = "document-reviewer")]
    DocumentReviewer,
}

#[derive(Debug, Args)]
pub struct SpecIdArgs {
    /// Spec files, or directories searched recursively for `*.md`. Default: the `--root` directory.
    pub paths: Vec<PathBuf>,
    /// The specs directory used when no paths are given (default `design/specs`, relative to
    /// the current directory); its `.ids` file is the ledger of every id ever assigned.
    #[arg(long, value_name = "DIR")]
    pub root: Option<PathBuf>,
    /// The ledger file (default `<root>/.ids`).
    #[arg(long, value_name = "FILE")]
    pub ledger: Option<PathBuf>,
    /// Print what would change; write nothing.
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(Debug, Args)]
pub struct SpecCoverageArgs {
    /// The specs directory (default `design/specs`).
    #[arg(long, value_name = "DIR")]
    pub root: Option<PathBuf>,
    /// Directories to search for test sources (repeatable; default: `tests` and `test` if present).
    #[arg(long, value_name = "DIR")]
    pub tests: Vec<PathBuf>,
    /// Exit 1 if any executable scenarios are unbound; default exit 0.
    #[arg(long)]
    pub require_all: bool,
}

#[derive(Debug, Args)]
pub struct DoctorArgs {
    /// The project's clone. Defaults to the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Exit 1 on any warning (unknown config sections and keys included), not just failures.
    #[arg(long)]
    pub strict: bool,
}

#[derive(Debug, Subcommand)]
pub enum WorkflowAction {
    /// Re-fetch the vendored workflow and print what changed.
    Update(WorkflowUpdateArgs),
    /// Layer resolution over the workflow rules.
    Rules(RulesArgs),
    /// Render the resolved workflow layers into what Claude Code reads.
    Sync,
    /// Validate capability spec files.
    Spec(SpecArgs),
    /// Goals (docs/design/goals-tier.md). Local.
    Goals(GoalsArgs),
    /// Architecture-tier elements. Local.
    Arch(ArchArgs),
    /// Exploration findings docs. Local.
    Explore(ExploreArgs),
    /// Trace links from goals down to scenarios. Local.
    Trace(TraceArgs),
}

#[derive(Debug, Args)]
pub struct WorkflowUpdateArgs {
    /// The project's clone. Defaults to the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Fetch this tag of the bridle repo instead of the one matching this binary.
    #[arg(long)]
    pub to: Option<String>,
}

#[derive(Debug, Args)]
pub struct InitArgs {
    /// The project's clone. Defaults to the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Project name, recorded as a comment (bridle takes the name from the directory).
    #[arg(long)]
    pub name: Option<String>,
    /// Integration branch. Defaults to the branch HEAD is on.
    #[arg(long)]
    pub integration: Option<String>,
    /// Workflow pack to enable (`packs = [STACK]`).
    #[arg(long, value_parser = ["python", "typescript"])]
    pub stack: Option<String>,
}

#[derive(Debug, Args)]
pub struct LinkArgs {
    /// A ticket ID (`br-yfjc`, or bare `yfjc`), a repo-relative document path
    /// (`docs/design/cli.md`) or a requirement or scenario ID (`r-1a2b`, `s-1a2b`).
    pub id: String,
}

#[derive(Debug, Args)]
pub struct DocsArgs {
    /// The topic to print; omit to list them.
    pub topic: Option<String>,
}

#[derive(Debug, Args)]
pub struct ReportArgs {
    /// The window ending now, like 24h, 48h, 90m or 2d.
    #[arg(long, default_value = "24h")]
    pub since: String,
    /// Save it as docs/reports/YYYY-MM-DD.md (Eastern date) and print the path; no commit.
    #[arg(long)]
    pub write: bool,
}

#[derive(Debug, Args)]
pub struct DevArgs {
    #[command(subcommand)]
    pub action: DevAction,
}

#[derive(Debug, Subcommand)]
pub enum DevAction {
    /// A throwaway daemon, gateway and UI on free ports, with its own login and fixture projects.
    Site(SiteArgs),
}

#[derive(Debug, Args)]
pub struct SiteArgs {
    #[command(subcommand)]
    pub action: SiteAction,
}

#[derive(Debug, Subcommand)]
pub enum SiteAction {
    /// Start a site in `.agent-site/<name>/` and print its URL and login.
    Up(SiteUpArgs),
    /// SIGTERM the site's recorded processes (checked by start time and argv) and delete it.
    Down(SiteDownArgs),
    /// Sites under this directory's `.agent-site/`, and whether their processes are alive.
    List,
}

#[derive(Debug, Args)]
pub struct SiteUpArgs {
    /// Default: `$BRIDLE_AGENT_NAME`, else a random word.
    #[arg(long)]
    pub name: Option<String>,
    /// The bridle-ui checkout to run (default: `../bridle-ui`).
    #[arg(long)]
    pub ui: Option<PathBuf>,
    /// Gateway only: no UI dev server (use the API with curl).
    #[arg(long)]
    pub no_ui: bool,
}

#[derive(Debug, Args)]
pub struct SiteDownArgs {
    /// Default: `$BRIDLE_AGENT_NAME`.
    pub name: Option<String>,
    /// Every site under this directory's `.agent-site/`.
    #[arg(long, conflicts_with = "name")]
    pub all: bool,
}

#[derive(Debug, Args)]
pub struct GatewayArgs {
    /// Re-execute in a new process group, logging to ~/.bridle/gateway.log; wait for health,
    /// print the URL and exit. Refused if a gateway already answers at the bind address.
    #[arg(long)]
    pub detach: bool,
    #[command(subcommand)]
    pub command: Option<GatewayCommand>,
}

#[derive(Debug, Subcommand)]
pub enum GatewayCommand {
    /// Read a password from stdin and print its argon2 hash for `[gateway] password_hash`.
    HashPassword,
    /// Write a launchd plist (macOS) or systemd user unit (Linux) that runs the gateway detached
    /// and restarts it on a crash; prints the commands to load it, never runs them.
    Install(GatewayInstallArgs),
    /// Say whether the gateway runs (pid, URL, build); exit 0 if so, 1 if not.
    Status,
    /// SIGTERM the gateway recorded in ~/.bridle/gateway.pid and wait up to 10 s for it to exit.
    Stop,
    /// Stop (not running is fine), then start like `bridle gateway --detach`.
    Restart,
}

#[derive(Debug, Args)]
pub struct GatewayInstallArgs {
    /// Overwrite an existing plist or unit.
    #[arg(long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct RestartArgs {
    /// First build the newest commit on main with green CI (`cargo install`, in the
    /// background), then restart into it; does nothing if none is newer than the last upgrade.
    #[arg(long)]
    pub upgrade: bool,
    /// Cancel a pending restart or upgrade drain instead of restarting: the daemon keeps running.
    #[arg(long, conflicts_with_all = ["upgrade", "postpone"])]
    pub cancel: bool,
    /// Don't start a restart or self-upgrade, and let a pending drain wait, for this long
    /// (`30m`, `2h`), e.g. while a land runs. Orchestrator, managers and the human.
    #[arg(long, value_name = "DUR", conflicts_with_all = ["upgrade", "cancel"])]
    pub postpone: Option<String>,
}

#[derive(Debug, Args)]
pub struct RebuildArgs {
    /// First fetch `origin/bridle/state`: fast-forward only, never overwrites a local branch
    /// that has state of its own (it says so and leaves both). Otherwise nothing is fetched.
    #[arg(long)]
    pub from_origin: bool,
}

#[derive(Debug, Args)]
pub struct SignArgs {
    #[command(subcommand)]
    pub action: SignAction,
}

#[derive(Debug, Subcommand)]
pub enum SignAction {
    /// One time: create the "bridle local signing" certificate in the login keychain and let
    /// codesign use it without a prompt. Needs the keychain password (prompted, or
    /// $BRIDLE_KEYCHAIN_PASSWORD).
    Setup,
    /// Sign a binary with the identity if it exists, else leave its ad-hoc signature.
    Binary {
        /// Defaults to this `bridle`.
        path: Option<PathBuf>,
    },
    /// Put a built binary at DEST atomically: sign a copy named `bridle`, rename it over DEST.
    Install { src: PathBuf, dest: PathBuf },
}

#[derive(Debug, Args)]
pub struct LaunchdArgs {
    #[command(subcommand)]
    pub action: LaunchdAction,
}

#[derive(Debug, Subcommand)]
pub enum LaunchdAction {
    /// Write `~/Library/LaunchAgents/dev.bridle.<project>.plist` and print the launchctl commands.
    Install(LaunchdInstallArgs),
    /// Remove the plist and print the launchctl bootout command.
    Uninstall,
}

#[derive(Debug, Args)]
pub struct LaunchdInstallArgs {
    /// The clone's main checkout. Defaults to the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Defaults to the repo's parent directory.
    #[arg(long)]
    pub workspace: Option<PathBuf>,
    /// Overwrite an existing plist.
    #[arg(long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct SystemdArgs {
    #[command(subcommand)]
    pub action: SystemdAction,
}

#[derive(Debug, Subcommand)]
pub enum SystemdAction {
    /// Write `~/.config/systemd/user/bridle-<project>.service` for `--project`, or for every
    /// project `[projects]` puts on this machine, and print the systemctl commands.
    Install(SystemdInstallArgs),
    /// Remove `bridle-<project>.service` for `--project` (required: the project may no longer be
    /// placed on this machine) and print the systemctl commands to run.
    Uninstall(SystemdUninstallArgs),
}

#[derive(Debug, Args)]
pub struct SystemdUninstallArgs {}

#[derive(Debug, Args)]
pub struct SystemdInstallArgs {
    /// Where the projects' clones live: each is `<dir>/<project>`, and `<dir>` is its
    /// workspace. Defaults to the current directory's parent.
    #[arg(long)]
    pub projects_dir: Option<PathBuf>,
    /// Overwrite existing unit files.
    #[arg(long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct ServeArgs {
    /// The clone's main checkout. Defaults to the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Defaults to the repo's parent directory.
    #[arg(long)]
    pub workspace: Option<PathBuf>,
    /// Defaults to `[daemon] listen` in config, else `127.0.0.1:0`.
    #[arg(long)]
    pub listen: Option<SocketAddr>,
    /// Re-exec into the background; logs to `<workspace>/.bridle/daemon.log`.
    #[arg(long)]
    pub detach: bool,
    /// Removed: use `bridle project take-over`, then serve.
    #[arg(long, hide = true)]
    pub take_over: bool,
    /// Load the config and exit 0 (or fail): the daemon runs this on a freshly built binary
    /// before restarting into it.
    #[arg(long, hide = true)]
    pub check: bool,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("prompt_source").args(["prompt", "prompt_file"])))]
#[command(group(ArgGroup::new("workdir_source").args(["worktree", "in_repo", "cwd"])))]
pub struct SpawnArgs {
    /// A role from `<repo>/.bridle/config.toml` (built-in: worker, manager, orchestrator).
    pub role: String,
    #[arg(long)]
    pub name: Option<String>,
    /// First user message; starts the first turn.
    #[arg(long)]
    pub prompt: Option<String>,
    /// Read the first user message from a file.
    #[arg(long)]
    pub prompt_file: Option<PathBuf>,
    /// New worktree `wt/<name>` on branch `bridle/<name>`.
    #[arg(long)]
    pub worktree: bool,
    /// With `--worktree`, the ref to branch from (default `HEAD`).
    #[arg(long, requires = "worktree")]
    pub base: Option<String>,
    /// Run in the clone's main checkout.
    #[arg(long)]
    pub in_repo: bool,
    /// Run in an explicit existing directory.
    #[arg(long)]
    pub cwd: Option<PathBuf>,
    #[arg(long)]
    pub model: Option<String>,
    /// Grant this tool for this one spawn only, beyond the role's
    /// `allowed_tools` (docs/design/agent-host/roles-and-config.md). Repeat
    /// for more than one.
    #[arg(long = "allow-tool", value_name = "TOOL")]
    pub allow_tool: Vec<String>,
    /// Set an environment variable in this one spawn's process only, e.g. a
    /// secret (docs/design/agent-host/roles-and-config.md). Never written to
    /// `.bridle/config.toml` or the role. Repeat for more than one.
    #[arg(long = "env", value_name = "KEY=VALUE", value_parser = parse_env_kv)]
    pub env: Vec<(String, String)>,
    /// Skip the budget governor's holding/paused check for this one spawn.
    #[arg(long)]
    pub ignore_budget: bool,
    /// Scope the agent to this component (repeatable); sets `BRIDLE_COMPONENTS`.
    /// Default: the spawner's claimed task's list.
    #[arg(long = "component", value_name = "ID")]
    pub component: Vec<String>,
    /// The ticket this agent is for; refused while the ticket is in its settle hold.
    #[arg(long, value_name = "ID")]
    pub ticket: Option<String>,
}

fn parse_env_kv(s: &str) -> Result<(String, String), String> {
    let (key, value) = s
        .split_once('=')
        .ok_or_else(|| format!("expected KEY=VALUE, got `{s}`"))?;
    if key.is_empty() {
        return Err(format!("expected KEY=VALUE, got `{s}`"));
    }
    Ok((key.to_string(), value.to_string()))
}

#[derive(Debug, Args)]
pub struct AgentsArgs {
    /// Include stopped/exited/crashed/lost agents too.
    #[arg(long)]
    pub all: bool,
    /// List every project in the local registry, with a project column.
    #[arg(long)]
    pub all_projects: bool,
}

#[derive(Debug, Args)]
pub struct ShowArgs {
    pub agent: String,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "lower")]
pub enum WhenArg {
    Now,
    Idle,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("text_source").args(["text", "text_file"])))]
pub struct SendArgs {
    /// `<name>` or `<name>@<project>` (docs/design/agent-addressing.md): an agent id/name,
    /// `human`, `role:<name>` for every live agent currently holding that role, or a session
    /// (`aide`, `advisor/<name>`, `orchestrator`); `bridle recipients` lists them. A bare name is
    /// on your own project; `@<project>` means the same as `--project`. Mail to another project
    /// is queued in your own daemon and retried until it arrives (`bridle message show <id>`).
    /// Left out with `--reply-to`: the reply goes to the principal that sent that message, on the
    /// daemon it sent from.
    pub to: Option<String>,
    /// Message body.
    #[arg(value_name = "TEXT")]
    pub text: Option<String>,
    /// Read the message body from a file (or `-` for stdin).
    #[arg(long)]
    pub text_file: Option<PathBuf>,
    /// Mark this as a question (expects a reply).
    #[arg(long)]
    pub question: bool,
    #[arg(long, value_enum, default_value = "now")]
    pub when: WhenArg,
    /// This message replies to an earlier one (an id from your inbox). With no recipient it is
    /// routed to that message's sender, on the project it came from.
    #[arg(long)]
    pub reply_to: Option<String>,
    /// About this task: the text is added as a note on its thread and the
    /// recipient gets a short message naming the task.
    #[arg(long)]
    pub task: Option<String>,
}

#[derive(Debug, Args)]
pub struct InboxArgs {
    #[command(subcommand)]
    pub action: Option<InboxAction>,
    /// Include already-read messages too (default: unread only). Only used by list.
    #[arg(long)]
    pub all: bool,
    /// Mark every listed message read. Only used by list. Agents' messages are read as soon
    /// as they list them, so only the human needs this.
    #[arg(long)]
    pub mark_read: bool,
}

#[derive(Debug, Subcommand)]
pub enum InboxAction {
    /// Show one message in full, including header and body, plus the reply command.
    Show(InboxShowArgs),
    /// Mark one or more messages read.
    Read(InboxReadArgs),
    /// Mark one or more messages unread again (the human only: what reaches an agent is read).
    Unread(InboxReadArgs),
}

#[derive(Debug, Args)]
pub struct MessagesArgs {
    /// Whose messages: `human`, a role (`aide`, `advisor`, `orchestrator`), `external:NAME[/SESSION]`
    /// or an agent name, optionally `@<project>`. Default: me. Bodies are shown only for my own.
    #[arg(long = "for")]
    pub for_: Option<String>,
    /// How many of the most recent (default 5).
    #[arg(long, default_value_t = 5)]
    pub last: u32,
    /// Only those created within this long, e.g. `30m`, `2h`, `1d`.
    #[arg(long)]
    pub since: Option<String>,
}

#[derive(Debug, Args)]
pub struct MessageArgs {
    #[command(subcommand)]
    pub action: MessageAction,
}

#[derive(Debug, Subcommand)]
pub enum MessageAction {
    /// Show a message's stage: `queued` (in my daemon's outbox, for mail to another daemon),
    /// `arrived` (stored on the recipient's daemon, recipient not yet woken) or `delivered`
    /// (the recipient received it; also read, for now). Takes an `o-NNNN` id from `send`, or
    /// an `m-NNNN` id.
    Show(MessageShowArgs),
    /// Send a message to an agent or the human inbox (same as top-level `send`).
    ///
    /// Addresses are `<name>@<project>`: see docs/design/agent-addressing.md.
    Send(SendArgs),
    /// Messages addressed to me (same as top-level `inbox`).
    Inbox(InboxArgs),
    /// Recent messages for me or any principal, with sent/delivered/read times and channels.
    List(MessagesArgs),
}

#[derive(Debug, Args)]
pub struct MessageShowArgs {
    pub id: String,
}

#[derive(Debug, Args)]
pub struct InboxShowArgs {
    pub id: String,
    /// Mark the message read after showing it (the human's show leaves it unread; an agent's
    /// show marks it read already).
    #[arg(long)]
    pub mark_read: bool,
}

#[derive(Debug, Args)]
pub struct InboxReadArgs {
    /// One or more message ids to mark as read.
    #[arg(required = true)]
    pub ids: Vec<String>,
}

#[derive(Debug, Args)]
pub struct InterruptArgs {
    pub agent: String,
    /// Also discard messages held for `--when idle` delivery.
    #[arg(long)]
    pub drop_held: bool,
}

#[derive(Debug, Args)]
pub struct StopArgs {
    pub agent: String,
    /// Skip the graceful stdin close; go straight to SIGTERM.
    #[arg(long)]
    pub now: bool,
}

#[derive(Debug, Args)]
pub struct ResumeArgs {
    pub agent: String,
    /// Skip the budget governor's holding/paused check for this one resume.
    #[arg(long)]
    pub ignore_budget: bool,
}

#[derive(Debug, Args)]
pub struct RenewArgs {
    pub agent: String,
    /// Skip the budget governor's holding/paused check for this one renew.
    #[arg(long)]
    pub ignore_budget: bool,
}

#[derive(Debug, Args)]
pub struct RmArgs {
    pub agent: String,
    /// Remove even with uncommitted changes in the worktree.
    #[arg(long)]
    pub force: bool,
    /// Delete the agent's branch too (default: keep it).
    #[arg(long)]
    pub delete_branch: bool,
}

#[derive(Debug, Args)]
pub struct AgentStatusArgs {
    /// Agent name or id, session identity (`aide`, `advisor/<name>`) or `orchestrator`,
    /// optionally `@<project>`.
    pub name: Option<String>,
}

#[derive(Debug, Args)]
pub struct WakeArgs {
    /// `external:advisor`, `external:advisor/<name>`, `human` or an agent name; must be you.
    /// With `--stop`, optional: the identity whose waits to end (default: this session's).
    #[arg(required_unless_present = "stop")]
    pub identifier: Option<String>,
    /// Give up after this many seconds (exit 4); the cap (and default) is 6900 s (1 h 55 min).
    #[arg(long, conflicts_with = "stop")]
    pub timeout: Option<u64>,
    /// End this session's open wait (or the identifier's) instead of waiting; the stopped
    /// waiter exits 5. A new wait from the same session also replaces the old one.
    #[arg(long)]
    pub stop: bool,
}

#[derive(Debug, Args)]
pub struct LogsArgs {
    pub agent: String,
    /// Keep polling for new lines every second.
    #[arg(long)]
    pub follow: bool,
    /// Print transcript lines verbatim instead of rendering them.
    #[arg(long)]
    pub raw: bool,
    /// Only lines after this transcript line number.
    #[arg(long)]
    pub since: Option<u64>,
}

#[derive(Debug, Args)]
pub struct EventsArgs {
    /// Keep streaming new events over SSE.
    #[arg(long)]
    pub follow: bool,
    #[arg(long)]
    pub since: Option<i64>,
    #[arg(long)]
    pub agent: Option<String>,
    /// Prefix match, e.g. `message.` or `agent.state`.
    #[arg(long)]
    pub kind: Option<String>,
    /// Only events about this message id.
    #[arg(long)]
    pub message: Option<String>,
    /// Only events about messages addressed to this principal (same spellings as `messages --for`).
    #[arg(long)]
    pub to: Option<String>,
}

#[derive(Debug, Args)]
pub struct WaitArgs {
    pub task: String,
    /// Return when the task is in this state (at once if it already is);
    /// default: return on the next state change.
    #[arg(long)]
    pub until: Option<bridle_api::TicketState>,
    /// Also return when a message to me arrives (or is already unread).
    #[arg(long)]
    pub or_message: bool,
    /// Give up after this many seconds (exit 4).
    #[arg(long)]
    pub timeout: Option<u64>,
}

#[derive(Debug, Args)]
pub struct UsageArgs {
    #[command(subcommand)]
    pub sub: Option<UsageSub>,
    /// Group by role, model, agent, name or session instead of the default per-agent breakdown.
    #[arg(long)]
    pub by: Option<UsageByArg>,
    /// Only turns started within this long, e.g. `30d`, `12h`, `45m`.
    #[arg(long)]
    pub since: Option<String>,
    /// Show the rate-limit history of this window (`five_hour`, `seven_day`, ...) instead.
    #[arg(long, value_name = "WINDOW")]
    pub history: Option<String>,
    /// Show the current week from the reset: its days and five-hour windows, with peaks and hits.
    #[arg(long, conflicts_with_all = ["history", "agent"])]
    pub week: bool,
    /// Show one agent instance's usage over time (name or id; removed agents too) instead.
    #[arg(long, value_name = "NAME|ID")]
    pub agent: Option<String>,
    /// Bucket size for `--agent`: `hour` or `day` (default `day`).
    #[arg(long, requires = "agent")]
    pub bucket: Option<UsageBucketArg>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "lower")]
pub enum UsageBucketArg {
    Hour,
    Day,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "lower")]
pub enum UsageByArg {
    Role,
    Model,
    Agent,
    /// Role -> name tree, hosted and external together, with share-of-week estimates.
    Name,
    /// Role -> name -> session tree, as `name` with every session.
    Session,
}

#[derive(Debug, Args)]
pub struct CostArgs {
    #[command(subcommand)]
    pub action: CostAction,
}

#[derive(Debug, Subcommand)]
pub enum CostAction {
    /// Measure each role's fixed context overhead (currently: the rendered
    /// system-prompt file) against the committed baseline
    /// (.bridle/cost-baseline.json).
    Audit(CostAuditArgs),
}

#[derive(Debug, Args)]
pub struct CostAuditArgs {
    /// Exit non-zero if any role grew more than the threshold over baseline
    /// (see bridle_daemon::cost_audit::GROWTH_THRESHOLD_PERCENT).
    #[arg(long)]
    pub check: bool,
}

#[derive(Debug, Args)]
pub struct BudgetArgs {
    /// Print the whole resolved `[[budget.schedule]]` (every period, its
    /// span and thresholds) instead of the status.
    #[arg(long)]
    pub schedule: bool,
    #[command(subcommand)]
    pub action: Option<BudgetAction>,
}

#[derive(Debug, Subcommand)]
pub enum BudgetAction {
    /// Idle the account for the human: stop idle agents, wind working ones
    /// down, and hold `bridle agent spawn`/`resume` until `release` (or `--for`/
    /// `--until` passes).
    #[command(group(ArgGroup::new("hold_duration").args(["for_", "until"])))]
    Hold(BudgetHoldArgs),
    /// End a `hold` early.
    Release,
    /// Force a `[[budget.schedule]]` period's thresholds (or `default` for
    /// the plain `[budget]` ones), like a thermostat: until `--until`, or
    /// else until the schedule would next change on its own.
    Override(BudgetOverrideArgs),
    /// Cancel an active `override` and revert to the schedule right away.
    OverrideClear,
    /// Set a live `max_workers` cap (lost on daemon restart), or `--clear` it.
    /// Never stops running workers; only blocks new spawns and resumes.
    MaxWorkers(BudgetMaxWorkersArgs),
}

#[derive(Debug, Args)]
pub struct BudgetMaxWorkersArgs {
    /// The new cap.
    #[arg(required_unless_present = "clear", conflicts_with = "clear")]
    pub n: Option<u32>,
    /// Revert to the configured `max_workers`.
    #[arg(long)]
    pub clear: bool,
}

#[derive(Debug, Args)]
pub struct BudgetHoldArgs {
    /// Hold for a duration, e.g. `3h`, `45m`, `90s`.
    #[arg(long = "for")]
    pub for_: Option<String>,
    /// Hold until this local time (`HH:MM`), today or tomorrow if already past.
    #[arg(long)]
    pub until: Option<String>,
}

#[derive(Debug, Args)]
pub struct BudgetOverrideArgs {
    /// A `[[budget.schedule]]` period name, or `default` for the plain
    /// `[budget]` thresholds.
    pub period: String,
    /// Force it until this local time (`HH:MM`), today or tomorrow if
    /// already past. Without this, it lasts until the schedule would next
    /// change on its own.
    #[arg(long)]
    pub until: Option<String>,
}

#[derive(Debug, Args)]
pub struct ScheduleArgs {
    #[command(subcommand)]
    pub action: ScheduleAction,
}

#[derive(Debug, Subcommand)]
pub enum ScheduleAction {
    /// Schedule a message. Prints its id and the next time it fires.
    Add {
        /// Who gets it, as `bridle send` takes it. Default: yourself (an agent).
        #[arg(long)]
        to: Option<String>,
        /// Fire once: RFC 3339, or `YYYY-MM-DD HH:MM` in --tz.
        #[arg(long, conflicts_with = "cron", required_unless_present = "cron")]
        at: Option<String>,
        /// Fire on a 5-field cron expression (minute hour day-of-month month day-of-week), in --tz.
        #[arg(long)]
        cron: Option<String>,
        /// IANA zone (default: the daemon's `[schedule] timezone`, America/New_York).
        #[arg(long)]
        tz: Option<String>,
        /// The message text.
        #[arg(long)]
        message: Option<String>,
        /// Read the message text from a file (or `-` for stdin).
        #[arg(long)]
        message_file: Option<PathBuf>,
    },
    /// List your schedules (the human sees all).
    List {
        /// Include ones that have finished.
        #[arg(long)]
        all: bool,
    },
    /// Remove a schedule.
    Rm { id: String },
}

#[derive(Debug, Args)]
pub struct TokenArgs {
    #[command(subcommand)]
    pub action: TokenAction,
}

#[derive(Debug, Subcommand)]
pub enum TokenAction {
    /// Mint an `external:<name>` token (human only). It is saved in `credentials.toml` when
    /// the project is known, and printed only with `--print` (or when it can't be saved).
    Create {
        #[arg(required_unless_present = "peer")]
        name: Option<String>,
        /// Mint a peer token for another daemon's mail forwarding, `peer:<machine>` (human
        /// only). Always printed: paste it under `[peer]` in the sending daemon's
        /// `credentials.toml`, keyed by this daemon's project. `<machine>` is the machine that
        /// SENDS to this project, not this one: one token per receiving project per sending
        /// machine, so mint it here, once for each project that machine sends to.
        #[arg(long, conflicts_with_all = ["name", "machine"])]
        peer: Option<String>,
        /// Mint a visitor, `external:<name>@<machine>`, for a principal on another machine.
        /// Always printed, to paste into that machine's `credentials.toml`.
        #[arg(long)]
        machine: Option<String>,
        /// With `--machine`: the project on that machine whose daemon receives the visitor's
        /// mail, so its replies come home (3haz). Must be reachable from this daemon with a
        /// `[peer]` token. Without it the visitor's inbox stays on this daemon.
        #[arg(long, requires = "machine", conflicts_with = "peer")]
        home: Option<String>,
        /// Print the token even when it is saved.
        #[arg(long)]
        print: bool,
    },
    /// Set up role tokens between machines over ssh, like ssh-copy-id (human only). With no
    /// options it pairs every role, for every project, on every machine; naming some narrows
    /// to exactly those. A second run changes nothing. Run it again after adding a role or a
    /// machine. Tokens travel only over ssh stdin/stdout, never argv or output.
    Pair {
        /// Machines to pair (default: this one and every `[machines]` entry).
        #[arg(long, value_delimiter = ',')]
        machines: Vec<String>,
        /// Projects to pair (default: every project on a selected machine).
        #[arg(long, value_delimiter = ',')]
        projects: Vec<String>,
        /// Roles to pair (default: every token role). For role tokens only.
        #[arg(long, value_delimiter = ',')]
        roles: Vec<String>,
        /// Token types: `role`, `peer` (default: both).
        #[arg(long, value_delimiter = ',')]
        tokens: Vec<crate::token_pair::TokenType>,
        /// Revoke and re-mint the selected tokens instead of keeping working ones.
        #[arg(long)]
        rotate: bool,
        /// Print the plan; mint and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Check that every token entry is accepted, read-only: each entry is tried from the machine
    /// that holds it against the daemon it is for. One line per machine, role and project:
    /// accepted, or refused with the reason. Exits non-zero if any is refused. `token pair`
    /// runs the same check as its last step. With no options it checks everything.
    Check {
        /// Machines holding the entries (default: this one and every `[machines]` entry).
        #[arg(long, value_delimiter = ',')]
        machines: Vec<String>,
        /// Projects to check (default: every project on a selected machine).
        #[arg(long, value_delimiter = ',')]
        projects: Vec<String>,
        /// Roles to check (default: every token role). For role tokens only.
        #[arg(long, value_delimiter = ',')]
        roles: Vec<String>,
        /// Token types: `role`, `peer` (default: both).
        #[arg(long, value_delimiter = ',')]
        tokens: Vec<crate::token_pair::TokenType>,
        /// Print the results as a JSON array.
        #[arg(long)]
        json: bool,
    },
    /// Helper for `token pair`: list this machine's project daemons as `<project> <port>`.
    #[command(hide = true)]
    PairProjects,
    /// Helper for `token pair`: exit 0 if `--project`'s entry for this role works.
    #[command(hide = true)]
    PairCheck {
        role: String,
        /// The machine the daemon is on, when not this one.
        #[arg(long)]
        machine: Option<String>,
        /// The home the token should have recorded (else it is not working). With no `--machine`
        /// the token must be direct: the machine's own orchestrator (br-j86p).
        #[arg(long)]
        home: Option<String>,
    },
    /// Helper for `token pair`: print a fresh token for the role on `--project`'s daemon.
    #[command(hide = true)]
    PairMint {
        role: String,
        /// The machine that will hold the token, when not this one.
        #[arg(long = "for")]
        for_machine: Option<String>,
        /// With `--for`: the visitor's home project on that machine (as `token create --home`).
        #[arg(long)]
        home: Option<String>,
        /// With `--for` and `--home`, for the holder's own machine: mint a direct token that
        /// records the home, and revoke the visitor token an earlier pair made (br-j86p).
        #[arg(long)]
        direct: bool,
    },
    /// Helper for `token pair`: store the token on stdin as the role's entry for `--project`.
    #[command(hide = true)]
    PairStore {
        role: String,
        /// The machine the daemon is on, when not this one.
        #[arg(long)]
        machine: Option<String>,
    },
    /// Helper for `token pair`: exit 0 if this machine holds a `[peer]` entry for `--project`.
    #[command(hide = true)]
    PairPeerHeld,
    /// Helper for `token pair`: exit 0 if `--project`'s daemon has an unrevoked `peer:<sender>`.
    #[command(hide = true)]
    PairPeerActive { sender: String },
    /// Helper for `token pair`: print a fresh `peer:<sender>` token from `--project`'s daemon.
    #[command(hide = true)]
    PairPeerMint { sender: String },
    /// List external tokens: name, created-at, revoked-or-not (human only).
    List,
    /// Revoke an `external:<name>` token (human only). An agent's own token
    /// isn't revoked this way; that happens through `bridle agent rm`.
    Revoke { name: String },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "kebab-case")]
pub enum TicketKindArg {
    Feature,
    Bug,
    Fix,
    Epic,
    Docs,
    Chore,
    Question,
    Research,
    Explore,
    ArchRevision,
    ReEvaluate,
    Incident,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum TicketSizeArg {
    S,
    M,
    L,
    None,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum TicketPriorityArg {
    Critical,
    Urgent,
    High,
    Normal,
    Low,
}

#[derive(Debug, Args)]
pub struct RowPriorityArgs {
    pub task: String,
    #[arg(value_enum, ignore_case = true)]
    pub priority: TicketPriorityArg,
}

#[derive(Debug, Args)]
pub struct RowKindArgs {
    pub task: String,
    #[arg(value_enum, ignore_case = true)]
    pub kind: TicketKindArg,
}

#[derive(Debug, Args)]
pub struct RowArgs {
    #[command(subcommand)]
    pub action: RowAction,
}

#[derive(Debug, Subcommand)]
pub enum RowAction {
    /// Create a ticket, `pending` until someone runs `ticket ready`, with title and kind.
    New(RowNewArgs),
    /// Show one ticket in full, including its body and thread.
    Show(RowShowArgs),
    /// Change a ticket's title or body (not its state).
    Edit(RowEditArgs),
    /// List every ticket: id, title, kind, state.
    List(RowListArgs),
    /// Mark a ticket ready to build: `open` -> `planned`.
    Plan(RowPlanArgs),
    /// Change a ticket's priority (critical, urgent, high, normal, low); recorded in its thread and as an event.
    Priority(RowPriorityArgs),
    /// Change a ticket's kind; only while it is `open`. Recorded in its thread and as an event.
    Kind(RowKindArgs),
    /// Drop a ticket (requires a reason, recorded in its thread).
    Drop(RowDropArgs),
    /// Mark a ticket integrated (merged), recording the merge commit in its thread.
    Done(RowDoneArgs),
    /// Record how a ticket was implemented (replaces an earlier summary).
    Summary(RowSummaryArgs),
    /// Bring a dropped or integrated ticket back.
    Reopen(RowReopenArgs),
    /// Pause a planned ticket: not claimable or startable until unheld (reason required).
    Hold(RowHoldArgs),
    /// Un-pause a held ticket: `held` -> `planned`.
    Unhold(RowUnholdArgs),
    /// Mark a claimed or planned ticket built: finished on a branch, waiting to land.
    Built(RowBuiltArgs),
    /// Send a built ticket back for rework: `built` -> `planned`, keeping its branch.
    SendBack(RowSendBackArgs),
    /// Mark a ticket 'hot fix urgent override': the only way to skip its settle period
    /// (recorded in its thread).
    HotFixUrgentOverride(RowHotFixArgs),
    /// Start watching a ticket as the calling principal (recorded in its thread).
    Watch(RowWatchArgs),
    /// Stop watching a ticket as the calling principal.
    Unwatch(RowWatchArgs),
    /// Add a comment to a ticket's thread (no question/answer semantics,
    /// doesn't affect readiness).
    #[command(alias = "note")]
    Comment(RowCommentArgs),
    /// Search for tickets by words in title, body, or summary.
    Search(RowSearchArgs),
    /// Claim a ready ticket for the calling principal.
    Claim(ClaimArgs),
    /// Release the calling principal's own claim.
    Release(ReleaseArgs),
    /// The highest queue tier with a startable ticket; with a ticket id, approve that `pending`
    /// ticket for work instead (`pending` -> `open`; the PM plans only open tickets).
    Ready(ReadyArgs),
    /// The queue: claimed tickets, then the tiers in rank order.
    Queue(QueueArgs),
    /// Merge a ticket's branch into the integration branch after the check passes.
    Land(LandArgs),
    /// Conflicts opened by `impact check`: list and resolve.
    Conflict(ConflictArgs),
    /// A ticket's declared impact: the spec ids and files it will touch.
    Impact(ImpactArgs),
    /// Ask a question against a ticket: blocks it until answered.
    Ask(AskArgs),
    /// Answer a ticket's open question.
    Answer(AnswerArgs),
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("body_source").args(["body", "body_file"])))]
pub struct RowNewArgs {
    pub title: String,
    #[arg(short = 'k', long, value_enum)]
    pub kind: TicketKindArg,
    #[arg(long)]
    pub body: Option<String>,
    /// Read the ticket body from a file (or `-` for stdin).
    #[arg(long)]
    pub body_file: Option<PathBuf>,
    /// Scope the ticket to this component (repeatable); none = repo-wide.
    #[arg(long = "component", value_name = "ID")]
    pub component: Vec<String>,
    /// Estimated size, so small tickets can be picked when budget is short.
    #[arg(long, value_enum, ignore_case = true)]
    pub size: Option<TicketSizeArg>,
    /// A to-do for the human: created planned and claimed by them, with one inbox
    /// message pointing at it. Put `[at restart]` or `[at next reboot]` in the title
    /// when it must wait for one.
    #[arg(long)]
    pub for_human: bool,
    /// How soon it's wanted; ranks the human's to-dos (default normal).
    #[arg(long, value_enum, ignore_case = true)]
    pub priority: Option<TicketPriorityArg>,
    /// Split from this ticket: the new ticket records it as its parent, inherits its watchers
    /// (you are still added), and the parent's thread names the new ticket.
    #[arg(long, value_name = "TASK")]
    pub from: Option<String>,
}

#[derive(Debug, Args)]
pub struct RowListArgs {
    /// Filter to tickets claimed by this principal: `me`, `human`, an agent
    /// name, or a full principal id.
    #[arg(long)]
    pub claimed_by: Option<String>,
    /// Only tickets naming this component or any descendant.
    #[arg(long, value_name = "ID")]
    pub component: Option<String>,
    /// Only tickets of this kind (`incident` lists the open incidents).
    #[arg(short = 'k', long, value_enum)]
    pub kind: Option<TicketKindArg>,
}

#[derive(Debug, Args)]
pub struct RowShowArgs {
    pub task: String,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("body_source").args(["body", "body_file"])))]
pub struct RowEditArgs {
    pub task: String,
    #[arg(long)]
    pub title: Option<String>,
    /// New body for a ticket with no file. Refused for one with a file: edit the file.
    #[arg(long)]
    pub body: Option<String>,
    /// As --body, read from a file (or `-` for stdin).
    #[arg(long)]
    pub body_file: Option<PathBuf>,
    /// Replace the ticket's components with these (repeatable).
    #[arg(long = "component", value_name = "ID")]
    pub component: Vec<String>,
    /// Make the ticket repo-wide (clear its components).
    #[arg(long, conflicts_with = "component")]
    pub no_component: bool,
    /// Set the ticket's estimated size.
    #[arg(long, value_enum, ignore_case = true)]
    pub size: Option<TicketSizeArg>,
}

#[derive(Debug, Args)]
pub struct RowPlanArgs {
    pub task: String,
}

#[derive(Debug, Args)]
pub struct RowDropArgs {
    pub task: String,
    #[arg(long)]
    pub reason: String,
}

#[derive(Debug, Args)]
pub struct RowDoneArgs {
    pub task: String,
    /// The merge commit. Optional only for a human to-do or an incident.
    #[arg(long, default_value = "")]
    pub commit: String,
    /// The branch that did the work.
    #[arg(long)]
    pub branch: Option<String>,
    /// For an incident: how it ended, sent to the agents that saw it.
    #[arg(long)]
    pub resolution: Option<String>,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("summary_source").required(true).args(["text", "file"])))]
pub struct RowSummaryArgs {
    pub task: String,
    /// The summary text.
    #[arg(long)]
    pub text: Option<String>,
    /// Read the summary from a file (or `-` for stdin).
    #[arg(long)]
    pub file: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct LandArgs {
    pub task: String,
    /// The branch to land; defaults to the claimant's.
    #[arg(long)]
    pub branch: Option<String>,
    /// Overrides `[integration] check`.
    #[arg(long, value_name = "CMD")]
    pub check_cmd: Option<String>,
    /// The commit the worker reported a green check on; a fast-forward landing of exactly this
    /// tip skips the check. Without it the check always runs.
    #[arg(long, value_name = "SHA")]
    pub checked_commit: Option<String>,
}

#[derive(Debug, Args)]
pub struct ProbeArgs {
    /// A claimed ticket id or an agent name.
    #[arg(conflicts_with = "branch", required_unless_present = "branch")]
    pub target: Option<String>,
    #[arg(long, value_name = "BRANCH")]
    pub branch: Option<String>,
}

#[derive(Debug, Args)]
pub struct ImpactArgs {
    #[command(subcommand)]
    pub action: ImpactAction,
}

#[derive(Debug, Subcommand)]
pub enum ImpactAction {
    /// Declare the ticket's impact, replacing any earlier declaration.
    Set(ImpactSetArgs),
    /// Print the ticket's declared impact.
    Show(ImpactShowArgs),
    /// Report overlaps between in-flight tickets' declared impact; exits 1 on a conflict.
    Check(ImpactCheckArgs),
}

#[derive(Debug, Args)]
pub struct ImpactCheckArgs {
    /// The specs directory read for the id -> capability map (default `design/specs`);
    /// unreadable specs skip the capability level.
    #[arg(long, value_name = "DIR", default_value = "design/specs")]
    pub specs: PathBuf,
}

#[derive(Debug, Args)]
pub struct ImpactSetArgs {
    pub task: String,
    /// Scenario or requirement id the ticket changes (repeatable).
    #[arg(long, value_name = "ID")]
    pub modify: Vec<String>,
    /// Requirement or capability id the ticket adds spec under (repeatable).
    #[arg(long, value_name = "ID")]
    pub add_under: Vec<String>,
    /// Spec id the ticket removes (repeatable).
    #[arg(long, value_name = "ID")]
    pub remove: Vec<String>,
    /// File glob the ticket touches (one or more).
    #[arg(long, value_name = "GLOB", num_args = 1..)]
    pub files: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ImpactShowArgs {
    pub task: String,
}

#[derive(Debug, Args)]
pub struct RowHotFixArgs {
    pub task: String,
    /// The human's words asking for the override. Only the human's say-so justifies it: not
    /// priority, a deadline, 'work it now' or an agent's own judgement of urgency.
    #[arg(long)]
    pub reason: String,
}

#[derive(Debug, Args)]
pub struct RowWatchArgs {
    pub task: String,
}

#[derive(Debug, Args)]
pub struct RowReopenArgs {
    pub task: String,
}

#[derive(Debug, Args)]
pub struct RowHoldArgs {
    pub task: String,
    /// Why it is paused (recorded in the thread).
    #[arg(long)]
    pub reason: String,
    /// Until when, in free text (e.g. "human reviews kzw2").
    #[arg(long)]
    pub until: Option<String>,
}

#[derive(Debug, Args)]
pub struct RowUnholdArgs {
    pub task: String,
}

#[derive(Debug, Args)]
pub struct RowBuiltArgs {
    pub task: String,
    /// The branch the work is on.
    #[arg(long)]
    pub branch: String,
    /// The commit the work is at.
    #[arg(long)]
    pub commit: String,
}

#[derive(Debug, Args)]
pub struct RowSendBackArgs {
    pub task: String,
    /// What to rework (recorded in the thread).
    #[arg(long)]
    pub reason: String,
}

#[derive(Debug, Args)]
#[command(group(ArgGroup::new("text_source").args(["text", "text_file"])))]
pub struct RowCommentArgs {
    pub task: String,
    pub text: Option<String>,
    /// Read the comment text from a file (or `-` for stdin).
    #[arg(long)]
    pub text_file: Option<PathBuf>,
    /// Also send this agent a short message naming the ticket (same as
    /// `bridle send <agent> --task <id>`).
    #[arg(long, value_name = "AGENT")]
    pub notify: Option<String>,
    /// Record the comment as the human's words, relayed by you.
    #[arg(long, conflicts_with = "notify")]
    pub for_human: bool,
}

#[derive(Debug, Args)]
pub struct RowSearchArgs {
    /// Search words; matches against title, body, and summary (all words must match, case-insensitive).
    pub words: Vec<String>,
}

#[derive(Debug, Args)]
pub struct OrchestratorArgs {
    #[command(subcommand)]
    pub action: OrchestratorAction,
}

#[derive(Debug, Subcommand)]
pub enum OrchestratorAction {
    /// The launcher's SessionStart hook: reads the hook JSON on stdin and records the session
    /// id and transcript path in `$BRIDLE_HOME/orchestrator.session`. Never fails.
    NoteSession,
    /// Leave recovery mode: the daemon's orchestrator supervisor resumes (relaunch, notes). It
    /// enters recovery when the pid file and the wake polls disagree and the orchestrator
    /// doesn't settle it.
    ClearRecovery,
    /// Stop the supervisor relaunching the orchestrator, until `release` (human only). Survives
    /// a daemon restart; no backoff is counted and no "not running" note is sent while held.
    Hold {
        /// Why, shown in `bridle status`.
        #[arg(long)]
        reason: Option<String>,
    },
    /// Clear the hold: supervision resumes at once (human only).
    Release,
    /// Every agent's handover note (same as `bridle handover`).
    Handover(HandoverArgs),
    /// Print a fresh session's opening context for a role.
    Prime(PrimeArgs),
    /// Wait for something the orchestrator should act on, print it and exit 0.
    WaitForWake(WaitForWakeArgs),
}

#[derive(Debug, Args)]
pub struct ReviewArgs {
    #[command(subcommand)]
    pub action: ReviewAction,
}

#[derive(Debug, Subcommand)]
pub enum ReviewAction {
    /// Put a document (path from the repo root) under review.
    Add { path: String },
    /// Take a document out of review.
    Remove { path: String },
    /// The documents under review.
    List,
    /// Close a comment thread (its ID, like c3, is on its first line): appends
    /// `resolved by human, <time>` to it in the document.
    Resolve { path: String, thread: String },
    /// Send a document's pending comment threads to its agent now, without waiting out the quiet
    /// period. Threads already marked "sent" stay out unless --resend.
    Now {
        path: String,
        /// Send threads already marked sent too.
        #[arg(long)]
        resend: bool,
    },
}

#[derive(Debug, Args)]
pub struct FocusArgs {
    #[command(subcommand)]
    pub action: Option<FocusAction>,
    /// With no subcommand: list every `[[focus]]` period (name, days, hours, mode).
    #[arg(long)]
    pub schedule: bool,
}

#[derive(Debug, Subcommand)]
pub enum FocusAction {
    // Bare `bridle focus` (no subcommand) shows the periods, the one in effect, the next change
    // and the override file, read locally (no daemon); `--json` prints it as one object.
    /// The UserPromptSubmit hook: inside a `quiet` period, prints context that nudges the human
    /// back to work on the first prompt and every 5 minutes after. Silent when no `[[focus]]`
    /// is configured, outside a period, or in a project with `focus_hours = false`. Never fails.
    Gate,
    /// The Stop hook: records that the agent finished replying to `~/.bridle/prompts.jsonl`
    /// (`event: "reply"`). Prints nothing. Never fails.
    Reply,
}

#[derive(Debug, Args)]
pub struct WaitForWakeArgs {
    /// Give up after this many seconds and print `nothing`; default and cap 6900 s (1 h 55 min).
    #[arg(long)]
    pub timeout: Option<u64>,
}

#[derive(Debug, Args)]
pub struct MailArgs {
    #[command(subcommand)]
    pub action: MailAction,
}

#[derive(Debug, Subcommand)]
pub enum MailAction {
    /// Poll the S3 inbound prefix and deliver the project's mail to the advisor or orchestrator;
    /// mail the human's questions and a daily digest through SES (`[mail]` in `~/.bridle/config.toml`; AWS credentials from the standard AWS chain).
    Run,
    /// Write a launchd plist (macOS) or systemd user unit (Linux) that runs `bridle mail run`
    /// for this project at login/boot and restarts it on a crash; prints the load commands and
    /// never runs them. Needs `[mail]` in `~/.bridle/config.toml` and a `mail` token.
    Install(MailInstallArgs),
    /// Remove the file `mail install` wrote and print the unload command.
    Uninstall,
}

#[derive(Debug, Args)]
pub struct UpArgs {
    /// Write a launchd plist / systemd user unit that runs `bridle up` at login/boot; prints the
    /// load commands and never runs them.
    #[arg(long)]
    pub install: bool,
    /// With --install: overwrite an existing plist or unit.
    #[arg(long, requires = "install")]
    pub force: bool,
    /// Print the tmux-resurrect hook lines that keep the pane tag across a tmux restore.
    #[arg(long, conflicts_with = "install")]
    pub print_tmux_hooks: bool,
}

#[derive(Debug, Args)]
pub struct MailInstallArgs {
    /// Overwrite an existing plist or unit.
    #[arg(long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct HandoverArgs {
    #[command(subcommand)]
    pub action: HandoverAction,
}

#[derive(Debug, Subcommand)]
pub enum HandoverAction {
    /// Record a new note, keyed by who you are (aide, advisor/<name>, an agent, the orchestrator)
    /// and this project; your next session gets the newest one. Then ask for your own restart:
    /// the orchestrator is relaunched by the daemon, an aide or advisor session restarts in its
    /// pane, a worker only records (the daemon resumes workers). `--no-restart` records only.
    Write {
        /// Read the note from this file, or `-` for stdin.
        #[arg(long)]
        file: PathBuf,
        /// Record the note and do not restart this session.
        #[arg(long)]
        no_restart: bool,
    },
    /// Deprecated: `write` now signals the restart. Kept so old role text keeps working.
    #[command(hide = true)]
    Done,
    /// List notes, newest first.
    List {
        /// Only this identity's notes (`aide`, `advisor/<name>`, `orchestrator`, `agent:<name>`).
        #[arg(long)]
        role: Option<String>,
    },
    /// Print one note.
    Show { id: String },
    /// Print the newest note (of `--role`, if given).
    Latest {
        #[arg(long)]
        role: Option<String>,
    },
}

#[derive(Debug, Args)]
pub struct PortArgs {
    #[command(subcommand)]
    pub action: PortAction,
}

#[derive(Debug, Subcommand)]
pub enum PortAction {
    /// Allocate a free port from `[ports] range`; prints the number.
    Alloc(PortAllocArgs),
    /// Free a port you allocated.
    Release(PortReleaseArgs),
    /// List allocated ports.
    List,
}

#[derive(Debug, Args)]
pub struct PortAllocArgs {
    /// The process using the port; the daemon frees the port once it exits.
    #[arg(long)]
    pub pid: Option<i32>,
    /// What the port is for.
    #[arg(long)]
    pub label: Option<String>,
}

#[derive(Debug, Args)]
pub struct PortReleaseArgs {
    pub port: u16,
}

#[derive(Debug, Args)]
pub struct ConflictArgs {
    #[command(subcommand)]
    pub action: ConflictAction,
}

#[derive(Debug, Subcommand)]
pub enum ConflictAction {
    /// List conflicts, open ones first.
    List,
    /// Record how a conflict was settled: exactly one of the three flags.
    Resolve(ConflictResolveArgs),
}

#[derive(Debug, Args)]
#[command(group = clap::ArgGroup::new("how").required(true))]
pub struct ConflictResolveArgs {
    /// The conflict id, e.g. C12.
    pub id: String,
    /// Not a real conflict; the reason is recorded.
    #[arg(long, value_name = "REASON", group = "how")]
    pub compatible: Option<String>,
    /// `A,B`: adds a `blocks` edge, A blocks B.
    #[arg(long, value_name = "A,B", value_delimiter = ',', group = "how")]
    pub order: Option<Vec<String>>,
    /// One ticket absorbs the other's change.
    #[arg(long, value_name = "TASK", group = "how")]
    pub merge_into: Option<String>,
}

#[derive(Debug, Args)]
pub struct AskArgs {
    pub task: String,
    pub text: String,
    /// Who to notify: an agent, `role:NAME`, `external:NAME` or `human`.
    /// Default: your spawner (an agent) or the human.
    #[arg(long)]
    pub to: Option<String>,
}

#[derive(Debug, Args)]
pub struct AnswerArgs {
    pub task: String,
    pub text: String,
}

#[derive(Debug, Args)]
pub struct ClaimArgs {
    pub task: String,
}

#[derive(Debug, Args)]
pub struct ReleaseArgs {
    pub task: String,
}

#[derive(Debug, Args)]
pub struct RulesArgs {
    #[command(subcommand)]
    pub action: RulesAction,
}

#[derive(Debug, Subcommand)]
pub enum RulesAction {
    /// Which layer wins a rule id, and what it shadowed.
    Explain(RulesExplainArgs),
    /// Everything the project layer (`<repo>/.bridle/rules`) does
    /// differently from the base and pack layers below it.
    Diff(RulesDiffArgs),
}

#[derive(Debug, Args)]
pub struct RulesExplainArgs {
    pub id: String,
    /// Resolve on top of this component's chain (L4, docs/design/components.md)
    /// instead of stopping at the project layer.
    #[arg(long)]
    pub component: Option<String>,
}

#[derive(Debug, Args)]
pub struct RulesDiffArgs {
    /// Diff the project layer against the layers below it. The only mode
    /// for now, so it's required rather than a silent default. Named
    /// `--project-layer`, not `--project` (docs/design/workflow-layers.md's
    /// own phrasing), because `--project` is already the global flag that
    /// selects a daemon by project name (docs/design/cli.md) and clap can't
    /// have both share that name with different types.
    #[arg(long)]
    pub project_layer: bool,
    /// Diff this component's chain against the layers below each of its
    /// components, instead of the project layer.
    #[arg(long)]
    pub component: Option<String>,
}

#[derive(Debug, Args)]
pub struct ReadyArgs {
    /// A `pending` ticket to open. Without it, list the highest startable queue tier.
    pub task: Option<String>,
    /// Fan out across every daemon registered on this machine (`bridle
    /// daemons`), not just the one `--url`/`--project`/discovery resolves.
    #[arg(long)]
    pub all: bool,
    /// Filter by role. A stub for now: tickets don't carry a role field yet
    /// (P0-1 gap), so this has nothing to filter on and is accepted but
    /// ignored.
    #[arg(long)]
    pub role: Option<String>,
}

#[derive(Debug, Args)]
pub struct QueueArgs {
    #[command(subcommand)]
    pub action: Option<QueueAction>,
}

#[derive(Debug, Subcommand)]
pub enum QueueAction {
    /// Replace the whole queue: reorder, add or remove by resending the
    /// tiers in the shape they should be. PM (or human) only.
    Set(QueueSetArgs),
    /// Append one new tier, ranked after every existing one. PM (or human)
    /// only.
    AddTier(QueueAddTierArgs),
}

#[derive(Debug, Args)]
pub struct QueueSetArgs {
    /// One tier, as its task ids, comma-separated, in rank order. Repeat
    /// for more than one tier: `--tier tw-1,tw-2 --tier tw-3`.
    #[arg(long = "tier", value_name = "TASK,TASK,...", required = true)]
    pub tiers: Vec<String>,
}

#[derive(Debug, Args)]
pub struct QueueAddTierArgs {
    /// The new tier's task ids, equally ranked.
    #[arg(required = true)]
    pub tasks: Vec<String>,
}

#[derive(Debug, Args)]
pub struct PaneArgs {
    #[command(subcommand)]
    pub action: PaneAction,
}

#[derive(Debug, Subcommand)]
pub enum PaneAction {
    /// Set the @bridle tmux pane option to the given name.
    Tag { name: String },
    /// Clear the @bridle tmux pane option.
    Untag,
}

#[derive(Debug, Args)]
pub struct AdvisorArgs {
    #[command(subcommand)]
    pub action: AdvisorAction,
}

#[derive(Debug, Subcommand)]
pub enum AdvisorAction {
    /// Send the brief (if any) to `external:advisor` as "For advisor <name>: ...", then run
    /// `bridle session advisor <name>` in a tmux pane: a split of the orchestrator's window, or
    /// a new window (`[tmux] advisor_pane` in ~/.bridle/config.toml). Outside tmux, prints the
    /// command to run.
    Start {
        /// The advisor's name (letters, digits, `-` and `_`).
        name: String,
        /// The brief: text, or `@path` to read it from a file.
        #[arg(long)]
        brief: Option<String>,
    },
}

#[derive(Debug, Args)]
pub struct SessionArgs {
    #[command(subcommand)]
    pub role: SessionRole,
}

#[derive(Debug, Subcommand)]
pub enum SessionRole {
    /// `bridle session orchestrator [--project <p>] [claude args]`. Records the pid and exit
    /// files the daemon's orchestrator supervisor reads.
    Orchestrator {
        /// Passed to `claude` as they are.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        claude_args: Vec<String>,
    },
    /// `bridle session advisor [--project <p>] [name] [claude args]`. A first argument is the
    /// advisor's name; the rest goes to `claude`.
    Advisor {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Restart a running advisor session in its tmux pane: `bridle session restart advisor/alice`.
    /// `--handover` (the default) asks the session to write a handover note first and waits for
    /// it; `--fresh` restarts at once with no context (the human's choice only). Without a
    /// pane, prints the command to run.
    Restart {
        /// The session's identifier as `bridle status` lists it (`advisor/<name>` or `advisor`).
        identifier: String,
        /// Have the session write a handover note first; the new session reads it (default).
        #[arg(long, conflicts_with = "fresh")]
        handover: bool,
        /// Restart with no handover: a clean slate.
        #[arg(long)]
        fresh: bool,
        /// Why, as the first sentence of the handover request (the scheduled `[[restart]]`).
        #[arg(long, conflicts_with = "fresh")]
        reason: Option<String>,
    },
    /// Stop a running advisor, aide or orchestrator session until it is started again:
    /// `bridle session stop advisor/alice`. Asks it for a handover note, waits for it, then ends
    /// the session (the tmux shell window stays). The orchestrator is also held. Prints how to
    /// start it again; the next session reads the note.
    Stop {
        /// `advisor/<name>`, `advisor`, `aide` or `orchestrator`.
        identifier: String,
    },
    /// Carry on past a session's context warning: `bridle session keep advisor/alice` records the
    /// human's override of the planned handover (none at the hard limit) and tells the session.
    /// It also cancels a scheduled restart that is waiting for its handover note.
    Keep {
        /// The session's identifier as `bridle status` lists it.
        identifier: String,
    },
    /// `bridle session aide [--project <p>] [claude args]`: the session that talks to the human
    /// about the running system (`external:aide`, token under `[aide]`).
    Aide {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        claude_args: Vec<String>,
    },
    /// List the running external sessions (orchestrator, advisors, aide, mail, statusline):
    /// identifier, machine, context, uptime and last activity.
    List {
        /// List every project in the local registry, with a project column.
        #[arg(long)]
        all_projects: bool,
    },
    /// An advisor session's SessionStart hook: reads the hook JSON on stdin and tells the daemon
    /// the Claude session id. Never fails.
    #[command(hide = true)]
    Note,
}

#[derive(Debug, Args)]
pub struct ProjectsArgs {
    #[command(subcommand)]
    pub action: ProjectsAction,
}

#[derive(Debug, Subcommand)]
pub enum ProjectsAction {
    /// Compare `[projects]` (project, machine, port) here and on every `[machines]` entry over
    /// ssh, and print the differences. Read-only unless `--apply`.
    Sync {
        /// Update the other machines to match this one: add missing entries and fix differing
        /// ones. Never deletes an entry this machine lacks.
        #[arg(long)]
        apply: bool,
    },
    /// Register a new project (register only; it creates no repo, starts no daemon and is not
    /// `setup`): adds `NAME = { machine, port }` to `[projects]` in ~/.bridle/config.toml
    /// (comments and other tables kept), then runs `projects sync --apply` so every machine has
    /// it, and `[mail] projects` follows (when `[mail]` is set). Refuses a name already listed.
    /// With no `--port` it takes one above the highest port in `[projects]` on any machine, so a
    /// later move never clashes (7401 for the first).
    Add(ProjectAddArgs),
    /// Make this machine the project's owner and exit: commits `owner.toml` on `bridle/state`,
    /// confirms origin has it, then moves the project's `[projects]` entry to this machine on
    /// every machine. It never serves and needs no daemon. Ownership by step of a transfer:
    /// stop the old daemon (it pushes its state; there is nothing else to give up), run this on
    /// the new machine, then start the daemon there. A second run changes nothing.
    TakeOver(TakeOverArgs),
    /// Stop the project here and give it up: stops its agents, its daemon, and its boot/restart
    /// units (unloaded and disabled, the files stay), pushes `bridle/state` and the integration
    /// branch and confirms origin has both, then pushes a `released` mark in `owner.toml` as the
    /// last commit. Lists what it leaves behind first and asks. Any failure is reported and exits
    /// non-zero, with the units as they were. Ownership by step of a transfer: 1 this command on
    /// the old machine; 2 the mark it pushes is the giving up; 3 `take-over` on the new machine,
    /// which refuses a project with no mark (`--force` for a dead machine); 4 start the daemon
    /// there. Stopping first also keeps the old unit from exiting 78 once ownership moves.
    Stop(ProjectStopArgs),
    /// Start the project's daemon here and keep it running: installs the launchd or systemd
    /// unit if it is missing, enables it (starts at boot, restarts after a crash) and starts it,
    /// and re-enables the mail bridge unit if one is installed. Safe to run again. Every run
    /// re-creates the project's missing tokens on every machine (the `token pair` code; it
    /// prints minted/kept per machine and fails naming an unreachable machine), and after a
    /// `take-over` carries over its scheduled messages from the old owner's stop. Step 4 of a
    /// transfer; this machine must already own the project. `--machine` runs it over ssh.
    Start(ProjectStartArgs),
    /// Read-only checks that the project can move to another machine; exits non-zero and says
    /// what to fix when any fails. Checks: no absolute or `~` `workflow` / `system_prompt` in
    /// `.bridle/config.toml` (fix those by hand; bridle does not rewrite them).
    Preflight(PreflightArgs),
    /// Before `stop`: hold new claims and spawns for this project only, tell every principal to
    /// finish, and wait (no timeout) until the stable-project check passes. Messages the
    /// orchestrator at the start and on each change, and names a drain that stops moving to it
    /// and to the human through aide. `--undo` lifts the hold. The hold is kept in the daemon's
    /// meta (`project.held`), so a restart restores it; a running drain asserts it again.
    Drain(ProjectDrainArgs),
    /// Bring a project that has a clone to fully set up on this machine, in one command: checks
    /// each step against the real state, prints the checklist, then does the unmet ones in order
    /// (register in `[projects]` and sync; `bridle/state` and the owner; the daemon's service;
    /// tokens; the mail bridge) by calling the same code as `projects add`, `project start`,
    /// `token pair` and `mail install`. It stops at the first failure, says the fix and to run
    /// the same command again; a second run only does what is missing. `--check` prints the
    /// checklist and changes nothing. A step it cannot tell shows `unknown` and the run exits
    /// non-zero. Run it inside the clone, or name a project whose daemon is running. Given a
    /// remote URL and no clone, it clones first (and `init`s), asking where the clone goes and,
    /// for a project with commits, whether to use its own branch or a `bridle-adopt` branch.
    Setup(ProjectSetupArgs),
}

#[derive(Debug, Args)]
pub struct ProjectSetupArgs {
    /// The project's name, or the URL of its remote (a git URL or path: it is cloned). A name
    /// defaults to `--project`, else the clone's directory name.
    pub target: Option<String>,
    /// The remote to clone when there is no clone yet (same as a URL given as `TARGET`). The
    /// human makes the empty repo; setup never creates one.
    #[arg(long)]
    pub remote: Option<String>,
    /// Where the new clone goes. Without it setup proposes `<base>/<name>-work/<name>` and asks
    /// to confirm or change it before writing anything (`-y` takes the proposal).
    #[arg(long)]
    pub root: Option<PathBuf>,
    /// The clone's main checkout, when it already exists. Defaults to the running daemon's of
    /// the project, else the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Defaults to the repo's parent directory.
    #[arg(long)]
    pub workspace: Option<PathBuf>,
    /// Print the checklist and change nothing; exits non-zero unless every step is done.
    #[arg(long)]
    pub check: bool,
    /// A project with commits: put bridle's files on the project's own branch.
    #[arg(long, conflicts_with = "adopt")]
    pub main: bool,
    /// A project with commits: put bridle's files on a new `bridle-adopt` branch and leave the
    /// project's own branches alone (the default).
    #[arg(long)]
    pub adopt: bool,
    /// Take the default for every question (root, main or adopt, aide token). Without a
    /// terminal and without this, setup lists the unanswered questions and exits 2.
    #[arg(short = 'y', long)]
    pub yes: bool,
}

#[derive(Debug, Args)]
pub struct ProjectAddArgs {
    /// The project's name (letters, digits, `.`, `_`, `-`).
    pub name: String,
    /// The machine that runs it: a key of `[machines]`. Defaults to this machine.
    #[arg(long)]
    pub machine: Option<String>,
    /// The daemon's port. Defaults to one above the highest port in `[projects]`.
    #[arg(long)]
    pub port: Option<u16>,
}

#[derive(Debug, Args)]
pub struct ProjectDrainArgs {
    /// The clone's main checkout. Defaults to the running daemon's, else the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Lift the hold and exit.
    #[arg(long)]
    pub undo: bool,
    /// Checkout paths that may stay dirty through the stable-project check.
    #[arg(long)]
    pub leave: Vec<String>,
}

#[derive(Debug, Args)]
pub struct PreflightArgs {
    /// The clone's main checkout. Defaults to the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Also check this machine (a key of `[machines]`) over ssh: bridle version, `claude` and
    /// `gh` logins, git push access, the project's toolchain, tmux, `[machine] name`, host name,
    /// timezone, AWS credentials when `[mail]` is set, WSL systemd and linger, the clone (asks
    /// before cloning) and a `projects sync` comparison. Each failure says what to run there.
    #[arg(long)]
    pub to: Option<String>,
    /// The clone's path on the `--to` machine (`~` is that machine's home). Defaults to the same
    /// path under `$HOME`, else `~/work/<project>-workspace/<project>`.
    #[arg(long, requires = "to")]
    pub path: Option<String>,
    /// Checkout paths that may stay dirty through the stable-project check; they are listed as LEFT.
    #[arg(long)]
    pub leave: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ProjectStartArgs {
    /// The clone's main checkout. Defaults to the running daemon's, else the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Defaults to the repo's parent directory.
    #[arg(long)]
    pub workspace: Option<PathBuf>,
    /// Run on this `[machines]` entry over ssh (needs `--project`).
    #[arg(long)]
    pub machine: Option<String>,
}

#[derive(Debug, Args)]
pub struct ProjectStopArgs {
    /// The clone's main checkout. Defaults to the running daemon's, else the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Defaults to the repo's parent directory.
    #[arg(long)]
    pub workspace: Option<PathBuf>,
    /// Do not ask before stopping.
    #[arg(long, short = 'y')]
    pub yes: bool,
    /// Print what stopping would leave behind and exit; stops nothing.
    #[arg(long)]
    pub list: bool,
    /// Run on this `[machines]` entry over ssh (needs `--project`).
    #[arg(long)]
    pub machine: Option<String>,
    /// Checkout paths that may stay dirty through the stable-project check; they are listed as LEFT.
    #[arg(long)]
    pub leave: Vec<String>,
}

#[derive(Debug, Args)]
pub struct TakeOverArgs {
    /// The clone's main checkout. Defaults to the current directory.
    #[arg(long)]
    pub repo: Option<PathBuf>,
    /// Defaults to the repo's parent directory.
    #[arg(long)]
    pub workspace: Option<PathBuf>,
    /// Take over although the old owner has not released the project (its machine is dead).
    /// Anything it never pushed is lost.
    #[arg(long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct MachineArgs {
    #[command(subcommand)]
    pub action: MachineAction,
}

#[derive(Debug, Subcommand)]
pub enum MachineAction {
    /// Exit 1, saying why, if this clone is listed in `[machine] tools_only` of ~/.bridle/config.toml.
    ToolsOnlyCheck(ToolsOnlyArgs),
    /// Install pre-commit and pre-push hooks that refuse in a tools-only clone. Safe to re-run;
    /// moves a hook that isn't bridle's to `<hook>.pre-bridle`. Run again once the clone is no
    /// longer listed to remove bridle's hooks and restore the moved ones.
    ToolsOnlyInstall(ToolsOnlyArgs),
    /// The pre-push hook's helper: reads git's ref lines on stdin and exits 1, saying why, for a
    /// push of the integration branch from a clone this machine does not own (8z7j).
    #[command(hide = true)]
    PushCheck(PushCheckArgs),
}

#[derive(Debug, Args)]
pub struct PushBranchArgs {
    /// Your own branch (default: the one checked out). Every option and refspec is taken only to
    /// be refused with a reason.
    #[arg(allow_hyphen_values = true, trailing_var_arg = true)]
    pub branch: Vec<String>,
}

#[derive(Debug, Args)]
pub struct PushCheckArgs {
    /// The remote name and URL git passes to the hook.
    #[arg(trailing_var_arg = true)]
    pub rest: Vec<String>,
}

#[derive(Debug, Args)]
pub struct ToolsOnlyArgs {
    /// The clone (default: the current directory's repository).
    #[arg(long)]
    pub repo: Option<std::path::PathBuf>,
}

#[derive(Debug, Args)]
pub struct MigrateArgs {
    /// Print what each pending migration would change; write nothing.
    #[arg(long)]
    pub dry_run: bool,
    /// Every project in the daemon registry (`bridle daemon list`), one at a time, stopping at the first failure. Default: the current directory's repository, or `--project NAME`.
    #[arg(long, conflicts_with = "project")]
    pub all: bool,
    /// Run this one migration by id (`NNNN-name`), including an opt-in one that a plain run only lists as pending-manual.
    #[arg(long, value_name = "ID", conflicts_with = "all")]
    pub only: Option<String>,
}

#[derive(Debug, Args)]
pub struct CompletionsArgs {
    /// The shell to generate completions for.
    #[arg(value_enum)]
    pub shell: Shell,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        let mut full = vec!["bridle"];
        full.extend_from_slice(args);
        Cli::try_parse_from(full)
    }

    #[test]
    fn spawn_worktree_and_in_repo_are_mutually_exclusive() {
        let err = parse(&["spawn", "worker", "--worktree", "--in-repo"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn spawn_worktree_and_cwd_are_mutually_exclusive() {
        let err = parse(&["spawn", "worker", "--worktree", "--cwd", "/tmp/x"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn spawn_base_requires_worktree() {
        let err = parse(&["spawn", "worker", "--base", "main"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn spawn_base_with_worktree_is_fine() {
        let cli = parse(&["spawn", "worker", "--worktree", "--base", "main"]).unwrap();
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn")
        };
        assert!(args.worktree);
        assert_eq!(args.base.as_deref(), Some("main"));
    }

    #[test]
    fn spawn_prompt_and_prompt_file_are_mutually_exclusive() {
        let err = parse(&[
            "spawn",
            "worker",
            "--prompt",
            "hi",
            "--prompt-file",
            "p.txt",
        ])
        .unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn spawn_plain_role_parses_with_no_workdir_override() {
        let cli = parse(&["spawn", "worker"]).unwrap();
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn")
        };
        assert_eq!(args.role, "worker");
        assert!(!args.worktree);
        assert!(!args.in_repo);
        assert_eq!(args.cwd, None);
    }

    #[test]
    fn spawn_allow_tool_is_repeatable_and_defaults_empty() {
        let cli = parse(&["spawn", "worker"]).unwrap();
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn")
        };
        assert!(args.allow_tool.is_empty());

        let cli = parse(&[
            "spawn",
            "worker",
            "--allow-tool",
            "WebSearch",
            "--allow-tool",
            "WebFetch",
        ])
        .unwrap();
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn")
        };
        assert_eq!(args.allow_tool, vec!["WebSearch", "WebFetch"]);
    }

    #[test]
    fn spawn_env_is_repeatable_and_defaults_empty() {
        let cli = parse(&["spawn", "worker"]).unwrap();
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn")
        };
        assert!(args.env.is_empty());

        let cli = parse(&[
            "spawn",
            "worker",
            "--env",
            "PIXELLAB_TOKEN=abc123",
            "--env",
            "DEEPINFRA_TOKEN=def456",
        ])
        .unwrap();
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn")
        };
        assert_eq!(
            args.env,
            vec![
                ("PIXELLAB_TOKEN".to_string(), "abc123".to_string()),
                ("DEEPINFRA_TOKEN".to_string(), "def456".to_string()),
            ]
        );
    }

    #[test]
    fn spawn_env_rejects_missing_equals() {
        let err = parse(&["spawn", "worker", "--env", "NOEQUALS"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
    }

    #[test]
    fn spawn_env_rejects_empty_key() {
        let err = parse(&["spawn", "worker", "--env", "=value"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ValueValidation);
    }

    #[test]
    fn spawn_env_allows_value_with_embedded_equals() {
        let cli = parse(&["spawn", "worker", "--env", "URL=https://a.example/b=c"]).unwrap();
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn")
        };
        assert_eq!(
            args.env,
            vec![("URL".to_string(), "https://a.example/b=c".to_string())]
        );
    }

    #[test]
    fn send_when_defaults_to_now() {
        let cli = parse(&["send", "w1", "hello"]).unwrap();
        let Command::Send(args) = cli.command else {
            panic!("expected send")
        };
        assert!(matches!(args.when, WhenArg::Now));
        assert_eq!(args.to.as_deref(), Some("w1"));
        assert_eq!(args.text.as_deref(), Some("hello"));
    }

    #[test]
    fn send_when_idle_parses() {
        let cli = parse(&["send", "human", "status?", "--when", "idle", "--question"]).unwrap();
        let Command::Send(args) = cli.command else {
            panic!("expected send")
        };
        assert!(matches!(args.when, WhenArg::Idle));
        assert!(args.question);
    }

    #[test]
    fn send_when_rejects_bad_value() {
        let err = parse(&["send", "w1", "hi", "--when", "soon"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn send_accepts_text_file() {
        let cli = parse(&["send", "w1", "--text-file", "msg.txt"]).unwrap();
        let Command::Send(args) = cli.command else {
            panic!("expected send")
        };
        assert_eq!(args.to.as_deref(), Some("w1"));
        assert_eq!(args.text, None);
        assert_eq!(
            args.text_file.as_deref(),
            Some(std::path::Path::new("msg.txt"))
        );
    }

    #[test]
    fn send_rejects_text_and_text_file_together() {
        let err = parse(&["send", "w1", "hello", "--text-file", "msg.txt"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn spawn_prompt_file_accepts_dash_for_stdin() {
        let cli = parse(&["spawn", "worker", "--prompt-file", "-"]).unwrap();
        let Command::Spawn(args) = cli.command else {
            panic!("expected spawn")
        };
        assert_eq!(args.prompt_file.as_deref(), Some(std::path::Path::new("-")));
    }

    #[test]
    fn send_text_file_accepts_dash_for_stdin() {
        let cli = parse(&["send", "w1", "--text-file", "-"]).unwrap();
        let Command::Send(args) = cli.command else {
            panic!("expected send")
        };
        assert_eq!(args.text_file.as_deref(), Some(std::path::Path::new("-")));
    }

    #[test]
    fn task_new_accepts_body_file() {
        let cli = parse(&[
            "task",
            "new",
            "title",
            "-k",
            "feature",
            "--body-file",
            "body.txt",
        ])
        .unwrap();
        let Command::Task(RowArgs {
            action: RowAction::New(args),
            ..
        }) = cli.command
        else {
            panic!("expected task new")
        };
        assert_eq!(args.title, "title");
        assert_eq!(args.body, None);
        assert_eq!(
            args.body_file.as_deref(),
            Some(std::path::Path::new("body.txt"))
        );
    }

    #[test]
    fn task_new_rejects_body_and_body_file_together() {
        let err = parse(&[
            "task",
            "new",
            "title",
            "-k",
            "feature",
            "--body",
            "text",
            "--body-file",
            "body.txt",
        ])
        .unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn task_new_body_file_accepts_dash_for_stdin() {
        let cli = parse(&["task", "new", "title", "-k", "feature", "--body-file", "-"]).unwrap();
        let Command::Task(RowArgs {
            action: RowAction::New(args),
            ..
        }) = cli.command
        else {
            panic!("expected task new")
        };
        assert_eq!(args.body_file.as_deref(), Some(std::path::Path::new("-")));
    }

    #[test]
    fn task_edit_accepts_body_file() {
        let cli = parse(&["task", "edit", "task-id", "--body-file", "body.txt"]).unwrap();
        let Command::Task(RowArgs {
            action: RowAction::Edit(args),
            ..
        }) = cli.command
        else {
            panic!("expected task edit")
        };
        assert_eq!(args.task, "task-id");
        assert_eq!(args.body, None);
        assert_eq!(
            args.body_file.as_deref(),
            Some(std::path::Path::new("body.txt"))
        );
    }

    #[test]
    fn task_edit_rejects_body_and_body_file_together() {
        let err = parse(&[
            "task",
            "edit",
            "task-id",
            "--body",
            "text",
            "--body-file",
            "body.txt",
        ])
        .unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn ticket_thread_commands_parse() {
        let cli = parse(&["ticket", "comment", "br-7fa2", "hi", "--notify", "mgr"]).unwrap();
        let Command::Ticket(args) = cli.command else {
            panic!("expected ticket")
        };
        let TicketAction::Comment(c) = args.action else {
            panic!("expected ticket comment")
        };
        assert_eq!((c.id.as_str(), c.text.as_deref()), ("br-7fa2", Some("hi")));
        assert_eq!(c.notify.as_deref(), Some("mgr"));
        for argv in [
            &["ticket", "note", "br-7fa2", "x"][..],
            &["ticket", "ask", "br-7fa2", "q?", "--to", "human"],
            &["ticket", "answer", "br-7fa2", "a"],
            &["ticket", "show", "br-7fa2"],
        ] {
            parse(argv).unwrap();
        }
    }

    #[test]
    fn task_comment_accepts_text_file() {
        let cli = parse(&["task", "comment", "task-id", "--text-file", "comment.txt"]).unwrap();
        let Command::Task(RowArgs {
            action: RowAction::Comment(args),
            ..
        }) = cli.command
        else {
            panic!("expected task comment")
        };
        assert_eq!(args.task, "task-id");
        assert_eq!(args.text, None);
        assert_eq!(
            args.text_file.as_deref(),
            Some(std::path::Path::new("comment.txt"))
        );
    }

    #[test]
    fn task_comment_rejects_text_and_text_file_together() {
        let err = parse(&[
            "task",
            "comment",
            "task-id",
            "text",
            "--text-file",
            "comment.txt",
        ])
        .unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::ArgumentConflict);
    }

    #[test]
    fn task_comment_text_file_accepts_dash_for_stdin() {
        let cli = parse(&["task", "comment", "task-id", "--text-file", "-"]).unwrap();
        let Command::Task(RowArgs {
            action: RowAction::Comment(args),
            ..
        }) = cli.command
        else {
            panic!("expected task comment")
        };
        assert_eq!(args.text_file.as_deref(), Some(std::path::Path::new("-")));
    }

    #[test]
    fn task_note_alias_still_works() {
        let cli = parse(&["task", "note", "task-id", "--text-file", "comment.txt"]).unwrap();
        let Command::Task(RowArgs {
            action: RowAction::Comment(args),
            ..
        }) = cli.command
        else {
            panic!("expected task comment (via note alias)")
        };
        assert_eq!(args.task, "task-id");
    }

    #[test]
    fn global_flags_work_before_and_after_the_subcommand() {
        let cli = parse(&["--json", "--project", "demo", "agents"]).unwrap();
        assert!(cli.json);
        assert_eq!(cli.project.as_deref(), Some("demo"));
        assert!(matches!(cli.command, Command::Agents(_)));
    }

    #[test]
    fn token_create_requires_a_name() {
        let err = parse(&["token", "create"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
        let cli = parse(&["token", "create", "orchestrator"]).unwrap();
        let Command::Token(t) = cli.command else {
            panic!("expected token")
        };
        let TokenAction::Create { name, .. } = t.action else {
            panic!("expected create")
        };
        assert_eq!(name.as_deref(), Some("orchestrator"));
    }

    #[test]
    fn token_list_and_revoke_parse() {
        let cli = parse(&["token", "list"]).unwrap();
        let Command::Token(t) = cli.command else {
            panic!("expected token")
        };
        assert!(matches!(t.action, TokenAction::List));

        let cli = parse(&["token", "revoke", "orchestrator"]).unwrap();
        let Command::Token(t) = cli.command else {
            panic!("expected token")
        };
        let TokenAction::Revoke { name } = t.action else {
            panic!("expected revoke")
        };
        assert_eq!(name, "orchestrator");
    }

    #[test]
    fn cost_audit_check_flag_parses() {
        let cli = parse(&["cost", "audit", "--check"]).unwrap();
        let Command::Cost(args) = cli.command else {
            panic!("expected cost")
        };
        let CostAction::Audit(audit) = args.action;
        assert!(audit.check);

        let cli = parse(&["cost", "audit"]).unwrap();
        let Command::Cost(args) = cli.command else {
            panic!("expected cost")
        };
        let CostAction::Audit(audit) = args.action;
        assert!(!audit.check);
    }

    #[test]
    fn rules_explain_parses() {
        let cli = parse(&["rules", "explain", "kiss"]).unwrap();
        let Command::Rules(args) = cli.command else {
            panic!("expected rules")
        };
        let RulesAction::Explain(e) = args.action else {
            panic!("expected rules explain")
        };
        assert_eq!(e.id, "kiss");
    }

    #[test]
    fn rules_diff_project_layer_parses() {
        let cli = parse(&["rules", "diff", "--project-layer"]).unwrap();
        let Command::Rules(args) = cli.command else {
            panic!("expected rules")
        };
        let RulesAction::Diff(d) = args.action else {
            panic!("expected rules diff")
        };
        assert!(d.project_layer);
    }

    #[test]
    fn rules_diff_still_parses_the_global_project_flag() {
        let cli = parse(&["--project", "track-web", "rules", "diff", "--project-layer"]).unwrap();
        assert_eq!(cli.project.as_deref(), Some("track-web"));
        let Command::Rules(args) = cli.command else {
            panic!("expected rules")
        };
        let RulesAction::Diff(d) = args.action else {
            panic!("expected rules diff")
        };
        assert!(d.project_layer);
    }

    #[test]
    fn rm_flags_parse() {
        let cli = parse(&["rm", "w1", "--force", "--delete-branch"]).unwrap();
        let Command::Rm(args) = cli.command else {
            panic!("expected rm")
        };
        assert!(args.force);
        assert!(args.delete_branch);
    }

    #[test]
    fn task_new_takes_title_and_kind() {
        let cli = parse(&["task", "new", "Add foo", "-k", "feature", "--body", "desc"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        let RowAction::New(a) = args.action else {
            panic!("expected task new")
        };
        assert_eq!(a.title, "Add foo");
        assert!(matches!(a.kind, TicketKindArg::Feature));
        assert_eq!(a.body.as_deref(), Some("desc"));
    }

    #[test]
    fn task_new_kind_uses_kebab_case_arch_revision() {
        let cli = parse(&["task", "new", "x", "-k", "arch-revision"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        let RowAction::New(a) = args.action else {
            panic!("expected task new")
        };
        assert!(matches!(a.kind, TicketKindArg::ArchRevision));
    }

    #[test]
    fn task_new_requires_kind() {
        let err = parse(&["task", "new", "Add foo"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn task_summary_and_done_branch_parse() {
        let cli = parse(&["task", "summary", "tw-1234", "--text", "did it"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("not task")
        };
        assert!(
            matches!(args.action, RowAction::Summary(a) if a.text.as_deref() == Some("did it"))
        );
        assert!(parse(&["task", "summary", "tw-1234"]).is_err());
        let cli = parse(&["task", "done", "tw-1", "--commit", "a", "--branch", "b"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("not task")
        };
        assert!(matches!(args.action, RowAction::Done(a) if a.branch.as_deref() == Some("b")));
    }

    #[test]
    fn task_done_takes_an_optional_commit() {
        let cli = parse(&["task", "done", "tw-1234"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        assert!(matches!(args.action, RowAction::Done(a) if a.commit.is_empty()));
        let cli = parse(&["task", "done", "tw-1234", "--commit", "abc123"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        assert!(matches!(args.action, RowAction::Done(a) if a.commit == "abc123"));
    }

    #[test]
    fn task_drop_requires_reason() {
        let err = parse(&["task", "drop", "tw-1234"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);

        let cli = parse(&["task", "drop", "tw-1234", "--reason", "budget cut"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        let RowAction::Drop(a) = args.action else {
            panic!("expected task drop")
        };
        assert_eq!(a.task, "tw-1234");
        assert_eq!(a.reason, "budget cut");
    }

    #[test]
    fn task_reopen_and_show_and_list_parse() {
        let cli = parse(&["task", "reopen", "tw-1234"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        assert!(matches!(args.action, RowAction::Reopen(a) if a.task == "tw-1234"));

        let cli = parse(&["task", "show", "tw-1234"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        assert!(matches!(args.action, RowAction::Show(a) if a.task == "tw-1234"));

        let cli = parse(&["task", "list"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        assert!(matches!(args.action, RowAction::List(a) if a.claimed_by.is_none()));

        let cli = parse(&["task", "list", "--claimed-by", "me"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        assert!(matches!(args.action, RowAction::List(a) if a.claimed_by.as_deref() == Some("me")));
    }

    #[test]
    fn task_edit_takes_title_or_body() {
        let cli = parse(&["task", "edit", "tw-1234", "--title", "new title"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        let RowAction::Edit(a) = args.action else {
            panic!("expected task edit")
        };
        assert_eq!(a.task, "tw-1234");
        assert_eq!(a.title.as_deref(), Some("new title"));
        assert_eq!(a.body, None);
    }

    #[test]
    fn task_edit_size_none_parses() {
        let cli = parse(&["task", "edit", "tw-1234", "--size", "none"]).unwrap();
        let Command::Task(args) = cli.command else {
            panic!("expected task")
        };
        let RowAction::Edit(a) = args.action else {
            panic!("expected task edit")
        };
        assert_eq!(a.task, "tw-1234");
        assert!(matches!(a.size, Some(TicketSizeArg::None)));
    }

    #[test]
    fn port_alloc_parses() {
        let cli = parse(&["port", "alloc", "--pid", "42", "--label", "web"]).unwrap();
        let Command::Port(args) = cli.command else {
            panic!("expected port")
        };
        let PortAction::Alloc(a) = args.action else {
            panic!("expected alloc")
        };
        assert_eq!((a.pid, a.label.as_deref()), (Some(42), Some("web")));
        assert!(parse(&["port", "release"]).is_err());
    }

    #[test]
    fn conflict_resolve_parses() {
        let cli = parse(&["conflict", "resolve", "C12", "--order", "tw-1,tw-2"]).unwrap();
        let Command::Conflict(args) = cli.command else {
            panic!("expected conflict")
        };
        let ConflictAction::Resolve(a) = args.action else {
            panic!("expected resolve")
        };
        assert_eq!(a.order, Some(vec!["tw-1".to_string(), "tw-2".to_string()]));
        assert!(parse(&["conflict", "resolve", "C12"]).is_err());
        assert!(
            parse(&[
                "conflict",
                "resolve",
                "C12",
                "--compatible",
                "x",
                "--merge-into",
                "a"
            ])
            .is_err()
        );
    }

    #[test]
    fn rebuild_parses() {
        let cli = parse(&["rebuild"]).unwrap();
        assert!(matches!(cli.command, Command::Rebuild(_)));
    }

    #[test]
    fn handover_parses() {
        let cli = parse(&["handover", "write", "--file", "-"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Handover(HandoverArgs {
                action: HandoverAction::Write { .. }
            })
        ));
        assert!(parse(&["handover", "show", "h-0001"]).is_ok());
        assert!(parse(&["handover", "list"]).is_ok());
        assert!(matches!(
            parse(&["handover", "done"]).unwrap().command,
            Command::Handover(HandoverArgs {
                action: HandoverAction::Done
            })
        ));
        assert!(matches!(
            parse(&["handover", "write", "--file", "-", "--no-restart"])
                .unwrap()
                .command,
            Command::Handover(HandoverArgs {
                action: HandoverAction::Write {
                    no_restart: true,
                    ..
                }
            })
        ));
    }

    #[test]
    fn wait_for_wake_parses() {
        let cli = parse(&["wait-for-wake"]).unwrap();
        assert!(matches!(cli.command, Command::WaitForWake(_)));
        let cli = parse(&["wait-for-wake", "--timeout", "6900"]).unwrap();
        assert!(matches!(cli.command, Command::WaitForWake(ref a) if a.timeout == Some(6900)));
    }

    #[test]
    fn prime_orchestrator_parses() {
        let cli = parse(&["prime", "orchestrator"]).unwrap();
        let Command::Prime(args) = cli.command else {
            panic!("expected prime")
        };
        assert!(matches!(args.role, PrimeRoleArg::Orchestrator));
    }

    #[test]
    fn prime_rejects_unknown_role() {
        let err = parse(&["prime", "manager"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn prime_requires_a_role() {
        let err = parse(&["prime"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn ready_parses_all_and_role() {
        let cli = parse(&["ready", "--all", "--role", "worker"]).unwrap();
        let Command::Ready(args) = cli.command else {
            panic!("expected ready")
        };
        assert!(args.all);
        assert_eq!(args.role.as_deref(), Some("worker"));

        let cli = parse(&["ready"]).unwrap();
        let Command::Ready(args) = cli.command else {
            panic!("expected ready")
        };
        assert!(!args.all);
        assert_eq!(args.role, None);
    }

    #[test]
    fn inbox_list_defaults_to_no_action() {
        let cli = parse(&["inbox"]).unwrap();
        let Command::Inbox(args) = cli.command else {
            panic!("expected inbox")
        };
        assert!(args.action.is_none());
        assert!(!args.all);
        assert!(!args.mark_read);
    }

    #[test]
    fn inbox_list_with_flags_parses() {
        let cli = parse(&["inbox", "--all", "--mark-read"]).unwrap();
        let Command::Inbox(args) = cli.command else {
            panic!("expected inbox")
        };
        assert!(args.action.is_none());
        assert!(args.all);
        assert!(args.mark_read);
    }

    #[test]
    fn message_show_and_recipients_parse() {
        let cli = parse(&["message", "show", "o-0007"]).unwrap();
        let Command::Message(args) = cli.command else {
            panic!("expected message")
        };
        let MessageAction::Show(show) = args.action else {
            panic!("expected show")
        };
        assert_eq!(show.id, "o-0007");
        assert!(matches!(
            parse(&["recipients"]).unwrap().command,
            Command::Recipients
        ));
    }

    #[test]
    fn inbox_show_parses() {
        let cli = parse(&["inbox", "show", "m-1234"]).unwrap();
        let Command::Inbox(args) = cli.command else {
            panic!("expected inbox")
        };
        let InboxAction::Show(show) = args.action.as_ref().expect("show action") else {
            panic!("expected show action")
        };
        assert_eq!(show.id, "m-1234");
        assert!(!show.mark_read);
    }

    #[test]
    fn inbox_show_with_mark_read_parses() {
        let cli = parse(&["inbox", "show", "m-1234", "--mark-read"]).unwrap();
        let Command::Inbox(args) = cli.command else {
            panic!("expected inbox")
        };
        let InboxAction::Show(show) = args.action.as_ref().expect("show action") else {
            panic!("expected show action")
        };
        assert_eq!(show.id, "m-1234");
        assert!(show.mark_read);
    }

    #[test]
    fn inbox_read_parses_single_id() {
        let cli = parse(&["inbox", "read", "m-1234"]).unwrap();
        let Command::Inbox(args) = cli.command else {
            panic!("expected inbox")
        };
        let InboxAction::Read(read) = args.action.as_ref().expect("read action") else {
            panic!("expected read action")
        };
        assert_eq!(read.ids, vec!["m-1234"]);
    }

    #[test]
    fn inbox_read_parses_multiple_ids() {
        let cli = parse(&["inbox", "read", "m-1234", "m-5678", "m-abcd"]).unwrap();
        let Command::Inbox(args) = cli.command else {
            panic!("expected inbox")
        };
        let InboxAction::Read(read) = args.action.as_ref().expect("read action") else {
            panic!("expected read action")
        };
        assert_eq!(read.ids, vec!["m-1234", "m-5678", "m-abcd"]);
    }

    #[test]
    fn inbox_read_requires_at_least_one_id() {
        let err = parse(&["inbox", "read"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn budget_help_parses_without_panic() {
        let cli = parse(&["budget", "--help"]).unwrap_err();
        assert_eq!(cli.kind(), clap::error::ErrorKind::DisplayHelp);
    }

    #[test]
    fn budget_schedule_parses() {
        let cli = parse(&["budget", "--schedule"]).unwrap();
        let Command::Budget(args) = cli.command else {
            panic!("expected budget")
        };
        assert!(args.schedule);
        assert!(args.action.is_none());
    }

    #[test]
    fn status_help_parses_without_panic() {
        let cli = parse(&["status", "--help"]).unwrap_err();
        assert_eq!(cli.kind(), clap::error::ErrorKind::DisplayHelp);
    }

    #[test]
    fn prime_help_parses_without_panic() {
        let cli = parse(&["prime", "--help"]).unwrap_err();
        assert_eq!(cli.kind(), clap::error::ErrorKind::DisplayHelp);
    }

    #[test]
    fn task_help_parses_without_panic() {
        let cli = parse(&["task", "--help"]).unwrap_err();
        assert_eq!(cli.kind(), clap::error::ErrorKind::DisplayHelp);
    }

    #[test]
    fn usage_help_parses_without_panic() {
        let cli = parse(&["usage", "--help"]).unwrap_err();
        assert_eq!(cli.kind(), clap::error::ErrorKind::DisplayHelp);
    }

    #[test]
    fn completions_zsh_parses() {
        let cli = parse(&["completions", "zsh"]).unwrap();
        let Command::Completions(args) = cli.command else {
            panic!("expected completions")
        };
        assert_eq!(args.shell, clap_complete::Shell::Zsh);
    }

    #[test]
    fn completions_bash_parses() {
        let cli = parse(&["completions", "bash"]).unwrap();
        let Command::Completions(args) = cli.command else {
            panic!("expected completions")
        };
        assert_eq!(args.shell, clap_complete::Shell::Bash);
    }

    #[test]
    fn completions_fish_parses() {
        let cli = parse(&["completions", "fish"]).unwrap();
        let Command::Completions(args) = cli.command else {
            panic!("expected completions")
        };
        assert_eq!(args.shell, clap_complete::Shell::Fish);
    }
}
