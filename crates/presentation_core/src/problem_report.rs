use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use mech_comm_application::dto::{AppConfig, PipelineEvent};
use serde_json::{json, Value};

use crate::event_log::LoggedPipelineEvent;

#[derive(Debug, Clone, PartialEq)]
struct DiagnosticMatch {
    utterance_id: Option<u64>,
    seq: Option<u64>,
    audio_path: Option<String>,
}

pub(crate) fn write_stt_problem_report(
    events: &[LoggedPipelineEvent],
    event_id: u64,
    config: &AppConfig,
    selected_profile: Option<&str>,
) -> Result<PathBuf, String> {
    let Some((index, entry)) = events
        .iter()
        .enumerate()
        .find(|(_, entry)| entry.id == event_id)
    else {
        return Err(format!(
            "event {event_id} is no longer available in the log"
        ));
    };

    let PipelineEvent::FinalText { text, latency_ms } = &entry.event else {
        return Err("only final STT phrases can be marked as problems".into());
    };

    let root = PathBuf::from(&config.dev.diagnostics.dir);
    let session_dir = latest_session_dir(&root)
        .unwrap_or_else(|| root.join(format!("session-manual-{}", now_ms())));
    let reports_dir = session_dir.join("problem_reports");
    fs::create_dir_all(&reports_dir).map_err(|e| {
        format!(
            "create problem reports dir '{}': {e}",
            reports_dir.display()
        )
    })?;

    let diag = find_diagnostic_match(&session_dir, text, entry.logged_at_unix_ms);
    let base_name = format!("report-{}-event-{}", now_ms(), event_id);
    let audio = copy_report_audio(&session_dir, &reports_dir, &base_name, diag.as_ref())?;
    let commands = command_context_after(events, index);
    let command_status = command_status(&commands);
    let default_issue_type = issue_type_from_status(command_status);

    let report = json!({
        "schema_version": 1,
        "kind": "stt_confusion_report",
        "default_issue_type": default_issue_type,
        "created_at_unix_ms": now_ms(),
        "source": {
            "ui_event_id": event_id,
            "ui_logged_at_unix_ms": entry.logged_at_unix_ms,
            "diagnostics_session_dir": session_dir.to_string_lossy(),
            "diagnostics_event_seq": diag.as_ref().and_then(|m| m.seq),
            "utterance_id": diag.as_ref().and_then(|m| m.utterance_id),
        },
        "stt": {
            "text": text,
            "latency_ms": latency_ms,
        },
        "command_context": {
            "status": command_status,
            "commands": commands,
        },
        "profile": {
            "selected_profile": selected_profile.or(config.active_profile_id.as_deref()),
        },
        "analyzer": {
            "name": "phonetic_analyzer_v3",
            "min_confidence": config.command_analyzer.min_confidence,
            "max_ngram_length": config.command_analyzer.max_ngram_length,
            "v3": config.command_analyzer.v3,
            "execution_gate": config.command_analyzer.execution_gate,
        },
        "audio": audio,
        "nearby_events": nearby_events(events, index),
    });

    let report_path = reports_dir.join(format!("{base_name}.json"));
    let bytes = serde_json::to_vec_pretty(&report)
        .map_err(|e| format!("serialize problem report json: {e}"))?;
    fs::write(&report_path, bytes)
        .map_err(|e| format!("write problem report '{}': {e}", report_path.display()))?;

    Ok(report_path)
}

fn latest_session_dir(root: &Path) -> Option<PathBuf> {
    let read_dir = fs::read_dir(root).ok()?;
    read_dir
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with("session-") || !entry.metadata().ok()?.is_dir() {
                return None;
            }
            let modified = entry.metadata().ok()?.modified().unwrap_or(UNIX_EPOCH);
            Some((path, modified))
        })
        .max_by_key(|(_, modified)| *modified)
        .map(|(path, _)| path)
}

fn find_diagnostic_match(
    session_dir: &Path,
    text: &str,
    logged_at_unix_ms: u64,
) -> Option<DiagnosticMatch> {
    let events_path = session_dir.join("events.jsonl");
    let content = fs::read_to_string(events_path).ok()?;
    let mut best: Option<(u64, DiagnosticMatch)> = None;
    let mut segments: Vec<(u64, String)> = Vec::new();

    for line in content.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if value.get("event_type").and_then(Value::as_str) == Some("diag_segment") {
            if let (Some(utterance_id), Some(audio_path)) = (
                value.get("utterance_id").and_then(Value::as_u64),
                value.get("audio_path").and_then(Value::as_str),
            ) {
                segments.push((utterance_id, audio_path.to_string()));
            }
            continue;
        }
        if value.get("event_type").and_then(Value::as_str) != Some("final_text") {
            continue;
        }
        let payload_text = value
            .get("payload")
            .and_then(|payload| payload.get("text"))
            .and_then(Value::as_str);
        if payload_text != Some(text) {
            continue;
        }
        let ts = value.get("ts_unix_ms").and_then(Value::as_u64).unwrap_or(0);
        let distance = ts.abs_diff(logged_at_unix_ms);
        let candidate = DiagnosticMatch {
            utterance_id: value.get("utterance_id").and_then(Value::as_u64),
            seq: value.get("seq").and_then(Value::as_u64),
            audio_path: None,
        };
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((distance, candidate));
        }
    }

    let mut matched = best.map(|(_, matched)| matched)?;
    if let Some(utterance_id) = matched.utterance_id {
        matched.audio_path = segments
            .into_iter()
            .rev()
            .find_map(|(id, path)| (id == utterance_id).then_some(path));
    }
    Some(matched)
}

fn copy_report_audio(
    session_dir: &Path,
    reports_dir: &Path,
    base_name: &str,
    diag: Option<&DiagnosticMatch>,
) -> Result<Value, String> {
    let Some(audio_path) = diag.and_then(|m| m.audio_path.as_deref()) else {
        return Ok(json!({
            "copied": false,
            "file": null,
            "source": null,
            "reason": "no diagnostics audio segment was found; enable dev.diagnostics.write_audio_segments",
        }));
    };
    let source = session_dir.join(audio_path);
    if !source.exists() {
        return Ok(json!({
            "copied": false,
            "file": null,
            "source": source.to_string_lossy(),
            "reason": "diagnostics audio segment path was recorded but the file is missing",
        }));
    }
    let dest_name = format!("{base_name}.wav");
    let dest = reports_dir.join(&dest_name);
    fs::copy(&source, &dest).map_err(|e| {
        format!(
            "copy report audio '{}' to '{}': {e}",
            source.display(),
            dest.display()
        )
    })?;
    Ok(json!({
        "copied": true,
        "file": dest_name,
        "source": source.to_string_lossy(),
    }))
}

fn command_context_after(events: &[LoggedPipelineEvent], index: usize) -> Vec<Value> {
    events
        .iter()
        .skip(index + 1)
        .take_while(|entry| !matches!(entry.event, PipelineEvent::FinalText { .. }))
        .filter_map(|entry| match &entry.event {
            PipelineEvent::CommandRecognized {
                schema_id,
                confidence,
                source_text,
                word_span,
            } => Some(json!({
                "event_id": entry.id,
                "type": "recognized",
                "schema_id": schema_id,
                "confidence": confidence,
                "source_text": source_text,
                "word_span": word_span,
            })),
            PipelineEvent::CommandBlocked {
                schema_id,
                confidence,
                source_text,
                word_span,
            } => Some(json!({
                "event_id": entry.id,
                "type": "blocked",
                "schema_id": schema_id,
                "confidence": confidence,
                "source_text": source_text,
                "word_span": word_span,
            })),
            PipelineEvent::CommandExecuted { schema_id, action } => Some(json!({
                "event_id": entry.id,
                "type": "executed",
                "schema_id": schema_id,
                "action": action,
            })),
            _ => None,
        })
        .collect()
}

fn command_status(commands: &[Value]) -> &'static str {
    if commands
        .iter()
        .any(|c| c.get("type").and_then(Value::as_str) == Some("executed"))
    {
        "executed"
    } else if commands
        .iter()
        .any(|c| c.get("type").and_then(Value::as_str) == Some("blocked"))
    {
        "blocked"
    } else if commands
        .iter()
        .any(|c| c.get("type").and_then(Value::as_str) == Some("recognized"))
    {
        "recognized"
    } else {
        "none"
    }
}

fn issue_type_from_status(status: &str) -> &'static str {
    match status {
        "none" => "false_negative",
        _ => "false_positive",
    }
}

fn nearby_events(events: &[LoggedPipelineEvent], index: usize) -> Vec<Value> {
    let start = index.saturating_sub(3);
    let end = (index + 6).min(events.len());
    events[start..end]
        .iter()
        .map(|entry| {
            json!({
                "event_id": entry.id,
                "event": entry.event,
                "formatted": entry.formatted,
            })
        })
        .collect()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logged(id: u64, event: PipelineEvent) -> LoggedPipelineEvent {
        LoggedPipelineEvent::new(id, event, mech_comm_application::dto::Language::En)
    }

    #[test]
    fn command_context_stops_at_next_final_text() {
        let events = vec![
            logged(
                1,
                PipelineEvent::FinalText {
                    text: "alpha".into(),
                    latency_ms: 1,
                },
            ),
            logged(
                2,
                PipelineEvent::CommandExecuted {
                    schema_id: "fire".into(),
                    action: "KeyPress".into(),
                },
            ),
            logged(
                3,
                PipelineEvent::FinalText {
                    text: "beta".into(),
                    latency_ms: 1,
                },
            ),
            logged(
                4,
                PipelineEvent::CommandExecuted {
                    schema_id: "reload".into(),
                    action: "KeyHold".into(),
                },
            ),
        ];

        let commands = command_context_after(&events, 0);

        assert_eq!(commands.len(), 1);
        assert_eq!(
            commands[0].get("schema_id").and_then(Value::as_str),
            Some("fire")
        );
        assert_eq!(command_status(&commands), "executed");
    }

    #[test]
    fn diagnostic_match_uses_nearest_final_text_and_segment_audio() {
        let dir = tempfile::tempdir().unwrap();
        let session = dir.path().join("session-1");
        fs::create_dir(&session).unwrap();
        fs::write(
            session.join("events.jsonl"),
            [
                r#"{"ts_unix_ms":1000,"seq":1,"event_type":"final_text","utterance_id":5,"payload":{"type":"final_text","text":"огонь","latency_ms":1}}"#,
                r#"{"ts_unix_ms":1010,"seq":2,"event_type":"diag_segment","utterance_id":5,"audio_path":"audio/utt-5.wav"}"#,
                r#"{"ts_unix_ms":2000,"seq":3,"event_type":"final_text","utterance_id":9,"payload":{"type":"final_text","text":"огонь","latency_ms":1}}"#,
                r#"{"ts_unix_ms":2010,"seq":4,"event_type":"diag_segment","utterance_id":9,"audio_path":"audio/utt-9.wav"}"#,
            ]
            .join("\n"),
        )
        .unwrap();

        let matched = find_diagnostic_match(&session, "огонь", 1980).unwrap();

        assert_eq!(matched.utterance_id, Some(9));
        assert_eq!(matched.seq, Some(3));
        assert_eq!(matched.audio_path.as_deref(), Some("audio/utt-9.wav"));
    }

    fn config_with_diag_dir(dir: &Path) -> AppConfig {
        let mut config = AppConfig::default();
        config.dev.diagnostics.dir = dir.to_string_lossy().into_owned();
        config
    }

    fn read_report(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn problem_report_marks_executed_as_false_positive() {
        let dir = tempfile::tempdir().unwrap();
        let config = config_with_diag_dir(dir.path());
        let events = vec![
            logged(
                1,
                PipelineEvent::FinalText {
                    text: "огонь".into(),
                    latency_ms: 1,
                },
            ),
            logged(
                2,
                PipelineEvent::CommandExecuted {
                    schema_id: "fire".into(),
                    action: "KeyPress".into(),
                },
            ),
        ];

        let path = write_stt_problem_report(&events, 1, &config, None).unwrap();
        let report = read_report(&path);

        assert_eq!(report["default_issue_type"], "false_positive");
        assert_eq!(report["command_context"]["status"], "executed");
    }

    #[test]
    fn problem_report_marks_unmatched_as_false_negative() {
        let dir = tempfile::tempdir().unwrap();
        let config = config_with_diag_dir(dir.path());
        let events = vec![logged(
            1,
            PipelineEvent::FinalText {
                text: "альфатакой".into(),
                latency_ms: 1,
            },
        )];

        let path = write_stt_problem_report(&events, 1, &config, None).unwrap();
        let report = read_report(&path);

        assert_eq!(report["default_issue_type"], "false_negative");
        assert_eq!(report["command_context"]["status"], "none");
    }

    #[test]
    fn problem_report_includes_blocked_source_text() {
        let dir = tempfile::tempdir().unwrap();
        let config = config_with_diag_dir(dir.path());
        let events = vec![
            logged(
                1,
                PipelineEvent::FinalText {
                    text: "есть мы захватили истребитель".into(),
                    latency_ms: 1,
                },
            ),
            logged(
                2,
                PipelineEvent::CommandBlocked {
                    schema_id: "call_fighter".into(),
                    confidence: 0.71,
                    source_text: "запрашиваю истребитель".into(),
                    word_span: Some((2, 4)),
                },
            ),
        ];

        let path = write_stt_problem_report(&events, 1, &config, None).unwrap();
        let report = read_report(&path);
        let command = &report["command_context"]["commands"][0];

        assert_eq!(report["default_issue_type"], "false_positive");
        assert_eq!(command["source_text"], "запрашиваю истребитель");
        assert_eq!(command["word_span"], serde_json::json!([2, 4]));
    }
}
