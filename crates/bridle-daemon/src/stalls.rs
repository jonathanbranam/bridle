//! The stall watch (br-446k): once a minute, the br-abnq diagnosis of every live session and
//! agent, plus the unread mail. One stall is one alert to the human and at most one note to each
//! sender; nothing is restarted or typed into.

use std::collections::{HashMap, HashSet};

use bridle_api::types::{IncidentSummary, Message, Verdict};
use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

use crate::diagnose::{NO_RECORD, NO_WAITER, SILENT, STOPPED};

/// Where [`Watch`]'s memory is kept, so a restart repeats no alert or note.
pub(crate) const META_KEY: &str = "stall_watch";

#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    pub prompt: Duration,
    pub no_waiter: Duration,
    /// Mail unread this long starts the diagnosis.
    pub unread: Duration,
    /// Mail to a recipient that isn't stuck is mentioned to its sender only after this.
    pub unread_working: Duration,
}

/// One recipient as diagnosed now.
#[derive(Debug, Clone)]
pub(crate) struct Seen {
    pub target: String,
    pub name: String,
    /// An interactive session (it hears mail through a waiter), not a spawned agent.
    pub session: bool,
    pub verdict: Verdict,
    pub why: Option<String>,
    /// No waiter is open anywhere for it.
    pub no_listener: bool,
    /// Stopped or held on purpose: nothing is said.
    pub on_purpose: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Cause {
    Prompt,
    NoWaiter,
    /// The diagnosis applies its own limit.
    Silent,
    /// No session record and no waiter: not known to be stuck, but there is cause to say so.
    NoRecord,
    /// A waiter is open and the mail is not taken.
    Deaf,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stall {
    name: String,
    cause: Option<Cause>,
    since: DateTime<Utc>,
    alerted: Option<DateTime<Utc>>,
    why: String,
    /// Senders already told.
    noted: HashSet<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Watch {
    /// Mail older than this is from before the watch existed.
    floor: Option<DateTime<Utc>>,
    stalls: HashMap<String, Stall>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Action {
    /// A question to the human.
    Alert(String),
    /// To `from`, about its oldest unread message `id` (and `more` others).
    /// `to` is the recipient\'s name; `reason` is `None` when no session of it listens here.
    Note {
        from: String,
        to: String,
        id: String,
        more: usize,
        minutes: i64,
        reason: Option<String>,
    },
}

fn cause(seen: &Seen) -> Option<Cause> {
    let why = seen.why.as_deref().unwrap_or("");
    match seen.verdict {
        Verdict::Stuck if why == NO_WAITER => Some(Cause::NoWaiter),
        Verdict::Stuck if why.starts_with(SILENT) => Some(Cause::Silent),
        Verdict::Stuck if why != STOPPED => Some(Cause::Prompt),
        Verdict::Unknown if seen.no_listener && why.starts_with(NO_RECORD) => Some(Cause::NoRecord),
        _ => None,
    }
}

pub(crate) fn clock(at: DateTime<Utc>, tz: Tz) -> String {
    at.with_timezone(&tz).format("%-I:%M %p").to_string()
}

impl Watch {
    pub(crate) fn tick(
        &mut self,
        now: DateTime<Utc>,
        seen: &[Seen],
        mail: &[Message],
        limits: &Limits,
        project: &str,
        tz: Tz,
    ) -> Vec<Action> {
        let floor = *self.floor.get_or_insert(now - limits.unread_working);
        let mut out = Vec::new();
        // Identities are shared: of two sessions with one address, the stuck one speaks.
        let mut by_target: HashMap<&str, &Seen> = HashMap::new();
        for s in seen {
            let slot = by_target.entry(&s.target).or_insert(s);
            if cause(slot).is_none() && cause(s).is_some() {
                *slot = s;
            }
        }
        self.stalls
            .retain(|t, _| by_target.contains_key(t.as_str()));
        for s in seen {
            let Some(s) = by_target.remove(s.target.as_str()) else {
                continue;
            };
            if s.on_purpose || s.why.as_deref() == Some(STOPPED) {
                self.stalls.remove(&s.target);
                continue;
            }
            let mut unread: Vec<&Message> = mail
                .iter()
                .filter(|m| {
                    m.to == s.target
                        && m.created_at >= floor
                        && !m.from.starts_with("system")
                        && m.from != m.to
                })
                .collect();
            unread.sort_by_key(|m| m.created_at);
            let overdue = unread
                .first()
                .is_some_and(|m| now - m.created_at >= limits.unread);
            let mut why = s.why.clone().unwrap_or_default();
            let mut found = cause(s);
            if found.is_none() && s.session && s.verdict == Verdict::Listening && overdue {
                found = Some(Cause::Deaf);
                why = "a waiter is open but the mail is not being taken".into();
            }
            let stall = self.stalls.entry(s.target.clone()).or_default();
            stall.name.clone_from(&s.name);
            match found {
                Some(c) => {
                    if stall.cause != Some(c) {
                        stall.cause = Some(c);
                        stall.since = now;
                    }
                    stall.why = why.clone();
                    let limit = match c {
                        Cause::Prompt => limits.prompt,
                        Cause::NoWaiter => limits.no_waiter,
                        Cause::Silent | Cause::Deaf => Duration::zero(),
                        Cause::NoRecord => limits.unread_working,
                    };
                    if stall.alerted.is_none() && now - stall.since >= limit {
                        stall.alerted = Some(now);
                        let what = if c == Cause::NoRecord {
                            format!("may be stuck (state unknown, no waiter open): {why}")
                        } else {
                            format!("is stuck: {why}")
                        };
                        let notes: String =
                            s.notes.iter().map(|n| format!(" Also: {n}.")).collect();
                        out.push(Action::Alert(format!(
                            "{name} on '{project}' {what}; for {min} min, since {at}.{notes} See `bridle agent status {name} --project {project}`.",
                            name = s.name,
                            min = (now - stall.since).num_minutes(),
                            at = clock(stall.since, tz),
                        )));
                    }
                }
                // Unknown is neither stuck nor recovered: an alert stays listed.
                None if s.verdict == Verdict::Unknown && stall.alerted.is_some() => {}
                None => {
                    stall.cause = None;
                    stall.alerted = None;
                }
            }
            for m in &unread {
                if stall.noted.contains(&m.from) {
                    continue;
                }
                let age = now - m.created_at;
                let reason = match (stall.alerted, found) {
                    // The human got the alert already.
                    (Some(_), _) if m.from == "human" => continue,
                    (Some(at), _) if age >= limits.unread => Some(format!(
                        "stuck: {}; the human was told at {}",
                        stall.why,
                        clock(at, tz)
                    )),
                    (Some(_), _) | (None, Some(_)) => continue,
                    (None, None) if s.verdict == Verdict::NotRunning && age >= limits.unread => {
                        None
                    }
                    (None, None) if age < limits.unread_working => continue,
                    (None, None) => match s.verdict {
                        Verdict::Working => Some("it is mid-turn, not stuck".into()),
                        Verdict::Listening => Some("it is idle, not stuck".into()),
                        _ => Some(format!("its state is unknown ({why})")),
                    },
                };
                stall.noted.insert(m.from.clone());
                out.push(Action::Note {
                    from: m.from.clone(),
                    to: s.name.clone(),
                    id: m.id.clone(),
                    more: unread.iter().filter(|o| o.from == m.from).count() - 1,
                    minutes: age.num_minutes(),
                    reason,
                });
            }
            if stall.cause.is_none() && stall.alerted.is_none() && unread.is_empty() {
                self.stalls.remove(&s.target);
            }
        }
        out
    }

    /// The stalls the human was told of, as `bridle status` lists them.
    pub(crate) fn incidents(&self) -> Vec<IncidentSummary> {
        let mut list: Vec<IncidentSummary> = self
            .stalls
            .values()
            .filter(|s| s.alerted.is_some())
            .map(|s| IncidentSummary {
                id: format!("stall:{}", s.name),
                title: format!("{} is stuck: {}", s.name, s.why),
                since: s.since,
            })
            .collect();
        list.sort_by(|a, b| a.id.cmp(&b.id));
        list
    }
}

#[cfg(test)]
mod tests {
    use bridle_api::types::{MessageKind, MessageState, When};

    use super::*;

    const AIDE: &str = "external:aide";

    fn limits() -> Limits {
        Limits {
            prompt: Duration::minutes(3),
            no_waiter: Duration::minutes(5),
            unread: Duration::minutes(5),
            unread_working: Duration::minutes(15),
        }
    }

    fn at(min: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + min * 60, 0).expect("time")
    }

    fn seen(verdict: Verdict, why: Option<&str>) -> Seen {
        Seen {
            target: AIDE.into(),
            name: "aide".into(),
            session: true,
            verdict,
            why: why.map(str::to_string),
            no_listener: false,
            on_purpose: false,
            notes: Vec::new(),
        }
    }

    fn msg(id: &str, from: &str, min: i64) -> Message {
        Message {
            id: id.into(),
            from: from.into(),
            to: AIDE.into(),
            body: "x".into(),
            kind: MessageKind::Note,
            reply_to: None,
            when: When::Now,
            state: MessageState::Pending,
            created_at: at(min),
            written_at: None,
            delivered_at: None,
            read_at: None,
            answered_by: None,
            answered_reply: None,
            answered_line: None,
            incident_task: None,
            from_project: None,
            from_address: None,
            to_address: None,
            reply_id: None,
            recipient_note: None,
        }
    }

    /// Ticks every minute in `from..=to`, returning each action with its minute.
    fn run(w: &mut Watch, from: i64, to: i64, s: &Seen, mail: &[Message]) -> Vec<(i64, Action)> {
        (from..=to)
            .flat_map(|m| {
                w.tick(
                    at(m),
                    std::slice::from_ref(s),
                    mail,
                    &limits(),
                    "p",
                    Tz::UTC,
                )
                .into_iter()
                .map(move |a| (m, a))
            })
            .collect()
    }

    fn alerts(actions: &[(i64, Action)]) -> Vec<i64> {
        actions
            .iter()
            .filter(|(_, a)| matches!(a, Action::Alert(_)))
            .map(|(m, _)| *m)
            .collect()
    }

    fn notes(actions: &[(i64, Action)]) -> Vec<(i64, &str, usize, &str)> {
        actions
            .iter()
            .filter_map(|(m, a)| match a {
                Action::Note {
                    from, more, reason, ..
                } => Some((
                    *m,
                    from.as_str(),
                    *more,
                    reason.as_deref().unwrap_or("not listening"),
                )),
                Action::Alert(_) => None,
            })
            .collect()
    }

    #[test]
    fn each_cause_alerts_once_at_its_limit() {
        for (why, limit) in [
            ("permission prompt", 3),
            ("question dialog", 3),
            (NO_WAITER, 5),
            ("in a turn with no activity for 15m", 0),
        ] {
            let mut w = Watch::default();
            let s = seen(Verdict::Stuck, Some(why));
            assert_eq!(alerts(&run(&mut w, 0, 60, &s, &[])), [limit], "{why}");
            assert_eq!(w.incidents().len(), 1);
        }
    }

    #[test]
    fn many_messages_make_one_alert_and_one_note_per_sender() {
        let mut w = Watch::default();
        let s = seen(Verdict::Stuck, Some("permission prompt"));
        let mail = [
            msg("m-1", "external:advisor", 0),
            msg("m-2", "external:advisor", 1),
            msg("m-3", "w1", 2),
        ];
        let got = run(&mut w, 0, 40, &s, &mail);
        assert_eq!(alerts(&got), [3]);
        let n = notes(&got);
        assert_eq!(n.len(), 2, "{n:?}");
        assert_eq!((n[0].0, n[0].1, n[0].2), (5, "external:advisor", 1));
        assert!(n[0].3.contains("permission prompt; the human was told at"));
        assert_eq!((n[1].0, n[1].1), (7, "w1"));
    }

    #[test]
    fn nothing_for_a_stop_on_purpose_or_a_long_turn_and_the_mid_turn_note_waits() {
        let mail = [msg("m-1", "w1", 0)];
        let mut w = Watch::default();
        let stopped = seen(Verdict::Stuck, Some(STOPPED));
        assert!(run(&mut w, 0, 60, &stopped, &mail).is_empty());
        let mut held = seen(Verdict::Stuck, Some(NO_WAITER));
        held.on_purpose = true;
        assert!(run(&mut w, 0, 60, &held, &mail).is_empty());
        let mut w = Watch::default();
        let working = seen(Verdict::Working, None);
        assert!(run(&mut w, 0, 60, &working, &[]).is_empty());
        let got = run(&mut w, 0, 60, &working, &mail);
        // The first tick here is minute 0 again, so the note is at 15.
        assert_eq!(alerts(&got), [] as [i64; 0]);
        assert_eq!(notes(&got), [(15, "w1", 0, "it is mid-turn, not stuck")]);
        assert!(w.incidents().is_empty());
    }

    #[test]
    fn unknown_is_not_alerted_without_cause() {
        let mut w = Watch::default();
        let s = seen(Verdict::Unknown, Some("unrecognised Claude Code status"));
        assert!(run(&mut w, 0, 60, &s, &[]).is_empty());
        let mut s = seen(Verdict::Unknown, Some(NO_RECORD));
        assert!(run(&mut w, 0, 60, &s, &[]).is_empty());
        s.no_listener = true;
        assert_eq!(alerts(&run(&mut w, 100, 160, &s, &[])), [115]);
    }

    #[test]
    fn mail_a_waiter_does_not_take_is_a_stall() {
        let mut w = Watch::default();
        let s = seen(Verdict::Listening, None);
        let got = run(&mut w, 0, 30, &s, &[msg("m-1", "w1", 0)]);
        assert_eq!(alerts(&got), [5]);
        assert_eq!(notes(&got).len(), 1);
    }

    #[test]
    fn recovery_clears_the_alert_and_a_new_stall_alerts_again() {
        let mut w = Watch::default();
        let stuck = seen(Verdict::Stuck, Some("permission prompt"));
        assert_eq!(alerts(&run(&mut w, 0, 10, &stuck, &[])), [3]);
        assert!(run(&mut w, 11, 11, &seen(Verdict::Working, None), &[]).is_empty());
        assert!(w.incidents().is_empty());
        assert_eq!(alerts(&run(&mut w, 12, 30, &stuck, &[])), [15]);
    }

    #[test]
    fn a_restart_repeats_nothing() {
        let mut w = Watch::default();
        let s = seen(Verdict::Stuck, Some("permission prompt"));
        let mail = [msg("m-1", "w1", 0)];
        assert_eq!(run(&mut w, 0, 10, &s, &mail).len(), 2);
        let saved = serde_json::to_string(&w).expect("save");
        let mut w: Watch = serde_json::from_str(&saved).expect("load");
        assert!(run(&mut w, 11, 30, &s, &mail).is_empty());
    }
}
