//! What Claude Code itself records about a running session: `<config>/sessions/<pid>.json` and
//! the transcript. Both are undocumented (verified on 2.1.353 and guarded by the contract
//! suite), so every field is optional and a caller treats a missing one as "don't know".
//!
//! `status` as observed: `busy` (in a turn), `idle` (turn over), `shell` (turn over with a
//! background shell running, e.g. a waiter), `waiting` with `waitingFor` `permission prompt` or
//! `input needed` (a question dialog). At the folder-trust dialog there is no record at all.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

/// How much of a transcript's end is read; a turn's last entries are far smaller.
const TAIL_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SessionRecord {
    pub pid: i32,
    pub session_id: Option<String>,
    pub cwd: Option<String>,
    pub name: Option<String>,
    pub status: Option<String>,
    pub waiting_for: Option<String>,
    /// Epoch milliseconds.
    pub started_at: Option<i64>,
    /// Epoch milliseconds.
    pub status_updated_at: Option<i64>,
}

/// `$CLAUDE_CONFIG_DIR`, else `~/.claude`.
pub fn config_dir() -> Option<PathBuf> {
    match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
        Some(v) => Some(v.into()),
        None => std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".claude")),
    }
}

/// Every readable record under `config`; unreadable or odd files are skipped.
pub fn read_all(config: &Path) -> Vec<SessionRecord> {
    let Ok(dir) = std::fs::read_dir(config.join("sessions")) else {
        return Vec::new();
    };
    dir.filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| serde_json::from_slice(&std::fs::read(p).ok()?).ok())
        .collect()
}

/// What the end of a transcript says about the last turn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TranscriptTail {
    /// The text of the last assistant entry when it is an API error (usage limit included).
    pub api_error: Option<String>,
    /// A tool call with no result yet, e.g. the one a permission prompt is about.
    pub pending_tool: Option<String>,
}

/// The tail of `record`'s transcript; empty when it can't be found or read.
pub fn transcript_tail(config: &Path, record: &SessionRecord) -> TranscriptTail {
    transcript_path(config, record)
        .and_then(|p| read_tail(&p).ok())
        .map(|t| parse_tail(&t))
        .unwrap_or_default()
}

/// When `record`'s transcript was last written.
pub fn transcript_modified(config: &Path, record: &SessionRecord) -> Option<std::time::SystemTime> {
    std::fs::metadata(transcript_path(config, record)?)
        .and_then(|m| m.modified())
        .ok()
}

fn transcript_path(config: &Path, record: &SessionRecord) -> Option<PathBuf> {
    let (Some(id), Some(cwd)) = (&record.session_id, &record.cwd) else {
        return None;
    };
    let slug: String = cwd
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    // The id comes from a file: refuse anything that could leave the directory.
    if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    Some(
        config
            .join("projects")
            .join(slug)
            .join(format!("{id}.jsonl")),
    )
}

fn read_tail(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL_BYTES)))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    // The first line may be cut; it fails to parse and is skipped.
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn parse_tail(text: &str) -> TranscriptTail {
    let mut tail = TranscriptTail::default();
    let mut pending: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let Ok(entry) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let blocks = entry["message"]["content"].as_array();
        match entry["type"].as_str() {
            Some("assistant") => {
                tail.api_error = (entry["isApiErrorMessage"] == true).then(|| {
                    blocks
                        .and_then(|b| b.iter().find_map(|c| c["text"].as_str()))
                        .map_or_else(String::new, shorten)
                });
                for c in blocks.into_iter().flatten() {
                    if c["type"] == "tool_use" {
                        let name = c["name"].as_str().unwrap_or("tool");
                        let what = c["input"]["command"]
                            .as_str()
                            .or_else(|| c["input"]["file_path"].as_str());
                        let call = match what {
                            Some(w) => format!("{name}: {}", shorten(w)),
                            None => name.to_string(),
                        };
                        pending.push((c["id"].as_str().unwrap_or("").to_string(), call));
                    }
                }
            }
            Some("user") => {
                for c in blocks.into_iter().flatten() {
                    if c["type"] == "tool_result" {
                        pending.retain(|(id, _)| c["tool_use_id"] != id.as_str());
                    }
                }
            }
            _ => {}
        }
    }
    tail.pending_tool = pending.pop().map(|(_, call)| call);
    tail
}

/// One line, at most 120 characters.
fn shorten(s: &str) -> String {
    let line = s.lines().next().unwrap_or("");
    match line.char_indices().nth(120) {
        Some((at, _)) => format!("{}...", &line[..at]),
        None => line.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_finds_the_api_error_and_the_unanswered_tool_call() {
        let t = parse_tail(concat!(
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"a","name":"Bash","input":{"command":"ls"}}]}}"#,
            "\n",
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"a"}]}}"#,
            "\n",
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"b","name":"Bash","input":{"command":"touch x"}}]}}"#,
        ));
        assert_eq!(t.pending_tool.as_deref(), Some("Bash: touch x"));
        assert_eq!(t.api_error, None);
        let t = parse_tail(
            r#"{"type":"assistant","isApiErrorMessage":true,"message":{"content":[{"type":"text","text":"Usage limit reached"}]}}"#,
        );
        assert_eq!(t.api_error.as_deref(), Some("Usage limit reached"));
    }
}
