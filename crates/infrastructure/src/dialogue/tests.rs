use super::*;

#[test]
#[ignore = "requires an isolated paused CommRelay with a temporary access token"]
fn paused_comm_relay_smoke() {
    let c = HttpClient::new(
        endpoint("http://127.0.0.1:19876").unwrap(),
        std::env::var("COMM_RELAY_TEST_TOKEN").unwrap(),
        Duration::from_secs(2),
    );
    let status = c.status().unwrap();
    assert_eq!(status.application, "comm-relay");
    assert_eq!(status.state, "paused");
    assert!(!status.ready);
    let catalogue = c.characters().unwrap();
    assert_eq!(catalogue.revision, status.characters_revision);
    assert!(catalogue
        .characters
        .iter()
        .any(|p| p.id == "jake" && p.voice_names.contains(&"Джейк".into())));
    assert_eq!(
        c.address(&Address {
            character_id: "jake".into(),
            request_id: "local-smoke".into(),
            text: "Как настроение?".into()
        })
        .unwrap_err()
        .code,
        "paused"
    );
}

use mech_comm_application::{
    dto::PipelineEvent,
    ports::{CommandAnalyzer, EventSink, GatedCommandAnalyzer, NoopSystemCommandEffects},
    use_cases::{ExecuteCommandOptions, ExecuteCommandUseCase},
};
use mech_comm_domain::{CommandAction, CommandSchema, RecognizedCommand};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, RwLock,
    },
    thread,
    time::Instant,
};

struct Fixture(String);
const TOKEN: &str = "test-credential-only";
impl Connection for Fixture {
    fn load(&self) -> Settings {
        Settings {
            server: self.0.clone(),
            enabled: true,
            by_name: true,
            ..Settings::default()
        }
    }
    fn save(&self, _: &Settings, _: &str) -> Result<(), Failure> {
        Ok(())
    }
    fn connect(&self, s: &Settings) -> Result<Box<dyn CommRelayClient>, Failure> {
        Ok(Box::new(HttpClient::new(
            endpoint(&s.server)?,
            TOKEN.into(),
            Duration::from_millis(250),
        )))
    }
}
struct Analyzer;
impl CommandAnalyzer for Analyzer {
    fn analyze(&self, words: &[String]) -> Vec<RecognizedCommand> {
        words
            .iter()
            .enumerate()
            .filter(|(_, w)| w.as_str() == "огонь")
            .map(|(i, _)| {
                RecognizedCommand::new_with_word_span("fire", 1.0, "огонь", Some((i, i + 1)))
                    .unwrap()
            })
            .collect()
    }
}
impl EventSink for Analyzer {
    fn emit(&self, _: PipelineEvent) {}
}

fn executor(url: String, voice: Arc<AtomicBool>) -> ExecuteCommandUseCase {
    let schema = CommandSchema::new(
        "fire",
        vec!["огонь".into()],
        CommandAction::key_press("f"),
        10,
        "Fire",
    )
    .unwrap();
    ExecuteCommandUseCase::new(
        Arc::new(crate::keyboard::NoopKeyboardController),
        Arc::new(GatedCommandAnalyzer::new(
            Arc::new(Analyzer),
            Default::default(),
        )),
        Arc::new(Analyzer),
        Arc::new(RwLock::new(vec![schema])),
        ExecuteCommandOptions::default(),
        voice,
        Arc::new(NoopSystemCommandEffects),
    )
    .with_dialogue(Arc::new(Fixture(url)), Box::<VoiceNameMatcher>::default())
}

const STATUS: &str = r#"{"api_version":1,"application":"comm-relay","ready":true,"state":"ready","capabilities":["character_dialogue"],"characters_revision":"opaque-A","limits":{"input_max_chars":300,"cooldown_seconds":3,"requests_per_hour":60}}"#;
const CAST: &str = r#"{"revision":"opaque-A","characters":[{"id":"jake","name":"Джейк","voice_names":["Джейк","Jake","Jake Black","Doc"],"capabilities":["dialogue"]},{"id":"other","name":"Other","voice_names":["Doc"],"capabilities":["dialogue"]}]}"#;
const ACK: &str = r#"{"status":"accepted","job_id":"job","character_id":"jake"}"#;

fn server(script: Vec<(u16, &str)>) -> (String, mpsc::Receiver<(String, String)>) {
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let (tx, rx) = mpsc::channel();
    let script: Vec<_> = script.into_iter().map(|(s, b)| (s, b.to_owned())).collect();
    thread::spawn(move || {
        for (status, body) in script {
            let (mut stream, _) = socket.accept().unwrap();
            let mut reader = BufReader::new(&stream);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(reader.read_line(&mut headers).unwrap() > 0);
            }
            let len = headers
                .lines()
                .find_map(|s| s.strip_prefix("Content-Length: "))
                .map_or(0, |n| n.parse().unwrap());
            let mut payload = vec![0; len];
            reader.read_exact(&mut payload).unwrap();
            assert!(headers.contains(&format!("Authorization: Bearer {TOKEN}\r\n")));
            tx.send((
                headers.lines().next().unwrap().into(),
                String::from_utf8(payload).unwrap(),
            ))
            .unwrap();
            if status == 0 {
                thread::sleep(Duration::from_millis(320));
                continue;
            }
            write!(
                stream,
                "HTTP/1.1 {status} Test\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    (url, rx)
}
fn wait(d: &Dialogue, until: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let start = Instant::now();
    loop {
        let view = d.snapshot();
        if until(&view) {
            return view;
        }
        assert!(
            start.elapsed() < Duration::from_secs(3),
            "state {} {:?}",
            view.state,
            view.error
        );
        thread::sleep(Duration::from_millis(5));
    }
}
#[test]
fn routing_preview_pause_duplicates_profile_and_timeout() {
    let (url, rx) = server(vec![(200, STATUS), (200, CAST), (0, ""), (202, ACK)]);
    let voice = Arc::new(AtomicBool::new(true));
    let uc = executor(url, voice.clone());
    let d = uc.dialogue.as_ref().unwrap();
    wait(d, |v| v.ready);
    assert_eq!(rx.recv().unwrap().0, "GET /api/external/status HTTP/1.1");
    assert_eq!(
        rx.recv().unwrap().0,
        "GET /api/external/characters HTTP/1.1"
    );
    let run = |text: &str, id| {
        uc.execute_traced(text, Some(id), Some(Instant::now()))
            .unwrap()
    };
    assert_eq!(run("Джейк огонь", 1).len(), 1);
    assert!(run("Джейк огонь", 1).is_empty());
    assert_eq!(run("Джейкин огонь", 2).len(), 1);
    assert!(run("Джейк", 3).is_empty());
    assert!(run("doc hello", 4).is_empty());
    let entries = d.snapshot().entries;
    assert_eq!(entries[0].error.as_ref().unwrap().code, "invalid_text");
    assert_eq!(entries[1].error.as_ref().unwrap().code, "ambiguous");
    uc.set_preview_only(true);
    assert!(run("Джейк почему огонь здесь", 5).is_empty());
    assert_eq!(d.snapshot().entries.last().unwrap().state, "preview");
    uc.set_preview_only(false);
    voice.store(false, Ordering::SeqCst);
    assert!(run("Связь, Джейк, огонь", 6).is_empty());
    voice.store(true, Ordering::SeqCst);
    let stale = Instant::now();
    uc.pause_for_profile();
    uc.finish_profile_load(true);
    assert!(uc
        .execute_traced("Связь Джейк огонь", Some(7), Some(stale))
        .unwrap()
        .is_empty());
    d.mute(true);
    assert!(run("Связь, Джейк, огонь", 8).is_empty());
    d.mute(false);
    assert!(run("СВЯЗЬ, jAkE Black — What's UP?", 9).is_empty());
    assert!(run("СВЯЗЬ, jAkE Black — What's UP?", 9).is_empty());
    let view = wait(d, |v| v.entries.last().unwrap().state == "accepted");
    assert!(!serde_json::to_string(&view).unwrap().contains(TOKEN));
    let (line, first) = rx.recv().unwrap();
    assert_eq!(line, "POST /api/external/address HTTP/1.1");
    assert_eq!(first, rx.recv().unwrap().1);
    let payload: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert_eq!(payload["character_id"], "jake");
    assert_eq!(payload["text"], "What's UP?");
    assert_eq!(payload["request_id"].as_str().unwrap().len(), 36);
    assert!(run("Связь Джейк огонь", 10).is_empty());
    assert_eq!(
        d.snapshot()
            .entries
            .last()
            .unwrap()
            .error
            .as_ref()
            .unwrap()
            .code,
        "cooldown"
    );
}
#[test]
fn revision_refreshes_aliases_and_rejections_are_final() {
    let status = STATUS.replace("opaque-A", "0");
    let cast = CAST.replace("opaque-A", "0").replace("Jake Black", "Ghost");
    let (url, rx) = server(vec![
        (200, STATUS),
        (200, CAST),
        (200, &status),
        (200, &cast),
        (429, r#"{"code":"hourly_limit","retry_after_ms":1800}"#),
        (200, &status),
    ]);
    let uc = executor(url, Arc::new(AtomicBool::new(true)));
    let d = uc.dialogue.as_ref().unwrap();
    wait(d, |v| v.ready);
    d.check(false);
    wait(d, |v| v.characters[0].voice_names.contains(&"Ghost".into()));
    uc.execute("Ghost, Hello").unwrap();
    let view = wait(d, |v| v.error.is_some());
    assert_eq!(view.error.unwrap().retry_after_ms, Some(1800));
    d.check(false);
    wait(d, |v| v.error.is_none());
    assert_eq!(
        rx.try_iter().filter(|(l, _)| l.starts_with("POST")).count(),
        1
    );
}
#[test]
fn offline_and_disabled_never_replay() {
    let (url, rx) = server(vec![
        (401, r#"{"code":"invalid_token"}"#),
        (200, STATUS),
        (200, CAST),
        (503, r#"{"code":"provider_unavailable"}"#),
    ]);
    let uc = executor(url.clone(), Arc::new(AtomicBool::new(true)));
    let d = uc.dialogue.as_ref().unwrap();
    let view = wait(d, |v| v.error.is_some());
    assert!(view.connected && !view.ready);
    assert_eq!(view.error.unwrap().code, "invalid_token");
    assert!(uc.execute("Связь Джейк огонь").unwrap().is_empty());
    assert_eq!(d.snapshot().error.unwrap().code, "invalid_token");
    d.check(false);
    wait(d, |v| v.ready);
    uc.execute("Связь Джейк Как настроение?").unwrap();
    let view = wait(d, |v| !v.ready);
    assert_eq!(view.error.unwrap().code, "provider_unavailable");
    assert!(rx.try_iter().last().unwrap().1.contains("Как настроение?"));
    d.check(false);
    wait(d, |v| !v.connected);
    d.configure(
        Settings {
            server: url,
            ..Default::default()
        },
        String::new(),
    )
    .unwrap();
    assert_eq!(uc.execute("Связь Джейк огонь").unwrap().len(), 1);
}
#[test]
fn only_numeric_loopback_or_pinned_localhost() {
    for bad in [
        "http://10.1.1.1:80",
        "http://localhost:80@evil",
        "https://localhost:80",
        "http://127.0.0.1:80/path",
        "http://evil:80",
    ] {
        assert!(endpoint(bad).is_err());
    }
    assert_eq!(
        endpoint("http://localhost:80").unwrap(),
        "http://127.0.0.1:80"
    );
    assert!(endpoint("http://[::1]:17877").is_ok());
}

#[test]
fn profile_change_cancels_waiting_address_and_timeout_retry() {
    let (url, rx) = server(vec![(200, STATUS), (200, CAST), (0, ""), (200, STATUS)]);
    let uc = executor(url, Arc::new(AtomicBool::new(true)));
    let d = uc.dialogue.as_ref().unwrap();
    wait(d, |v| v.ready);
    uc.execute("Связь Джейк первый").unwrap();
    for _ in 0..3 {
        rx.recv_timeout(Duration::from_secs(2)).unwrap();
    }
    uc.execute("Связь Джейк второй").unwrap();
    uc.execute("Связь Джейк третий").unwrap();
    assert_eq!(d.snapshot().error.unwrap().code, "queue_full");
    uc.pause_for_profile();
    uc.finish_profile_load(true);
    d.check(false);
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap().0,
        "GET /api/external/status HTTP/1.1"
    );
    assert!(d.snapshot().entries[..2]
        .iter()
        .all(|e| e.state == "cancelled"));
}
#[test]
fn character_rejection_forces_refresh_even_without_revision_change() {
    let cast = CAST.replace("Jake Black", "Ghost");
    let (url, rx) = server(vec![
        (200, STATUS),
        (200, CAST),
        (409, r#"{"code":"character_unavailable"}"#),
        (200, STATUS),
        (200, &cast),
    ]);
    let uc = executor(url, Arc::new(AtomicBool::new(true)));
    let d = uc.dialogue.as_ref().unwrap();
    wait(d, |v| v.ready);
    uc.execute("Jake hello").unwrap();
    wait(d, |v| v.characters[0].voice_names.contains(&"Ghost".into()));
    assert_eq!(rx.try_iter().count(), 5);
}
#[test]
fn status_rejects_foreign_servers_and_keeps_provider_state_separate() {
    for bad in [
        STATUS.replace("comm-relay", "test"),
        STATUS.replace("character_dialogue", "other"),
        STATUS.replace(":1,", ":2,"),
    ] {
        let (url, _rx) = server(vec![(200, &bad)]);
        let uc = executor(url, Arc::new(AtomicBool::new(true)));
        let v = wait(uc.dialogue.as_ref().unwrap(), |v| v.error.is_some());
        assert_eq!(v.error.unwrap().code, "incompatible");
    }
    for state in [
        "paused",
        "not_configured",
        "no_characters",
        "provider_backoff",
    ] {
        let body = STATUS
            .replace("true", "false")
            .replace("\"ready\",", &format!("\"{state}\","));
        let (url, _rx) = server(vec![(200, &body), (200, CAST)]);
        let uc = executor(url, Arc::new(AtomicBool::new(true)));
        let v = wait(uc.dialogue.as_ref().unwrap(), |v| v.connected);
        assert_eq!(v.state, state);
        assert!(!v.ready);
    }
}
#[test]
fn preferences_are_separate_and_corruption_defaults_off() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalConnection(dir.path().join("comm-relay.json"));
    let s = Settings {
        enabled: true,
        ..Default::default()
    };
    store.save(&s, "").unwrap();
    assert_eq!(store.load(), s);
    assert!(!fs::read_to_string(&store.0).unwrap().contains("token"));
    fs::write(&store.0, b"not JSON").unwrap();
    assert_eq!(store.load(), Settings::default());
}

#[test]
#[ignore = "requires an isolated local CommRelay fixture and loopback provider stubs"]
fn local_comm_relay_acceptance() {
    assert_eq!(
        std::env::var("COMM_RELAY_LOCAL_FIXTURE").as_deref(),
        Ok("stub-providers")
    );
    let uc = executor(
        "http://127.0.0.1:19877".into(),
        Arc::new(AtomicBool::new(true)),
    );
    let d = uc.dialogue.as_ref().unwrap();
    wait(d, |v| v.ready);
    assert!(uc
        .execute_traced(
            "Связь, Джейк, как настроение?",
            Some(1),
            Some(Instant::now())
        )
        .unwrap()
        .is_empty());
    let v = wait(d, |v| {
        v.entries.last().is_some_and(|e| e.state == "accepted")
    });
    assert_eq!(v.entries[0].text, "как настроение?");
}

#[test]
fn redirect_does_not_forward_bearer_even_to_another_loopback_port() {
    let source = TcpListener::bind("127.0.0.1:0").unwrap();
    let destination = TcpListener::bind("127.0.0.1:0").unwrap();
    destination.set_nonblocking(true).unwrap();
    let url = format!("http://{}", source.local_addr().unwrap());
    let target = destination.local_addr().unwrap();
    let responder = thread::spawn(move || {
        let (mut stream, _) = source.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") {
            assert!(reader.read_line(&mut headers).unwrap() > 0);
        }
        write!(stream,"HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{target}/\r\nContent-Length: 0\r\n\r\n").unwrap();
    });
    let client = HttpClient::new(url, TOKEN.into(), Duration::from_secs(1));
    assert!(client.status().is_err());
    responder.join().unwrap();
    assert_eq!(
        destination.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn corrected_name_preserves_question_and_game_priority() {
    let cast = CAST
        .replace("Джейк", "Фахад")
        .replace("Jake Black", "Мастер Фахад");
    let (url, rx) = server(vec![(200, STATUS), (200, &cast), (202, ACK)]);
    let uc = executor(url, Arc::new(AtomicBool::new(true)));
    let d = uc.dialogue.as_ref().unwrap();
    wait(d, |v| v.ready);
    assert_eq!(uc.execute("Фахат огонь").unwrap().len(), 1);
    uc.execute("Свясь Фахат привет").unwrap();
    assert!(d.snapshot().entries.is_empty());
    assert!(uc
        .execute("Связь, Мастер ФАХАТ — Как там огонь?!")
        .unwrap()
        .is_empty());
    let v = wait(d, |v| {
        v.entries.last().is_some_and(|e| e.state == "accepted")
    });
    assert_eq!(v.entries[0].heard_name.as_deref(), Some("Мастер ФАХАТ"));
    assert_eq!(v.entries[0].name, "Фахад");
    let payload: serde_json::Value =
        serde_json::from_str(&rx.try_iter().last().unwrap().1).unwrap();
    assert_eq!(payload["character_id"], "jake");
    assert_eq!(payload["text"], "Как там огонь?!");
    assert_eq!(payload.as_object().unwrap().len(), 3);
}

#[test]
fn strict_keyword_reserves_ambiguous_or_unmatched_names_even_in_soft_mode() {
    let cast = CAST
        .replace("Джейк", "Фахад")
        .replace("Other", "Фахан")
        .replace("[\"Doc\"]", "[\"Фахан\"]");
    let (url, rx) = server(vec![
        (200, STATUS),
        (200, &cast),
        (200, STATUS),
        (200, &cast),
        (200, STATUS),
        (200, &cast),
    ]);
    let uc = executor(url, Arc::new(AtomicBool::new(true)));
    let d = uc.dialogue.as_ref().unwrap();
    let mut settings = wait(d, |v| v.ready).settings;
    settings.by_name = false;
    settings.name_accuracy = NameAccuracy::Strict;
    d.configure(settings.clone(), String::new()).unwrap();
    wait(d, |v| v.ready);
    assert!(uc.execute("Связь Фахат огонь").unwrap().is_empty());
    assert_eq!(
        d.snapshot().entries[0].error.as_ref().unwrap().code,
        "unknown"
    );
    settings.name_accuracy = NameAccuracy::Soft;
    d.configure(settings, String::new()).unwrap();
    wait(d, |v| v.ready);
    uc.execute("Свясь Фахад вопрос").unwrap();
    uc.execute("Фахат вопрос").unwrap();
    assert!(d.snapshot().entries.is_empty());
    assert!(uc.execute("Связь Фахар огонь").unwrap().is_empty());
    assert_eq!(
        d.snapshot().entries[0].error.as_ref().unwrap().code,
        "ambiguous"
    );
    assert!(rx.try_iter().all(|(line, _)| line.starts_with("GET ")));
}

#[test]
fn previous_settings_default_to_balanced_and_all_modes_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let store = LocalConnection(dir.path().join("comm-relay.json"));
    fs::write(
        &store.0,
        r#"{"enabled":true,"server":"http://127.0.0.1:17877","keyword":"Эфир","by_name":true}"#,
    )
    .unwrap();
    let mut settings = store.load();
    assert_eq!(settings.name_accuracy, NameAccuracy::Balanced);
    assert!(settings.enabled && settings.by_name);
    assert_eq!(settings.keyword, "Эфир");
    for mode in [
        NameAccuracy::Strict,
        NameAccuracy::Soft,
        NameAccuracy::Balanced,
    ] {
        settings.name_accuracy = mode;
        store.save(&settings, "").unwrap();
        assert_eq!(store.load(), settings);
    }
}
