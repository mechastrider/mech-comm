//! Routing stays synchronous. Only the worker accesses the local HTTP API.
mod routing;
mod worker;

use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc, Mutex,
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub use routing::{name_words, CharacterNameMatcher, NameMatch};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NameAccuracy {
    Strict,
    #[default]
    Balanced,
    Soft,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub server: String,
    pub keyword: String,
    pub by_name: bool,
    #[serde(default)]
    pub name_accuracy: NameAccuracy,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            server: "http://127.0.0.1:17877".into(),
            keyword: "Связь".into(),
            by_name: false,
            name_accuracy: NameAccuracy::default(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Character {
    pub id: String,
    pub name: String,
    pub voice_names: Vec<String>,
    pub capabilities: Vec<String>,
}
#[derive(Deserialize)]
pub struct Catalogue {
    pub revision: String,
    pub characters: Vec<Character>,
}
#[derive(Default, Deserialize)]
pub struct Limits {
    pub input_max_chars: usize,
    pub cooldown_seconds: u64,
    pub requests_per_hour: u64,
}
#[derive(Deserialize)]
pub struct Status {
    pub api_version: u32,
    pub application: String,
    pub capabilities: Vec<String>,
    pub ready: bool,
    pub state: String,
    pub characters_revision: String,
    pub limits: Limits,
}
#[derive(Serialize)]
pub struct Address {
    pub request_id: String,
    pub character_id: String,
    pub text: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub code: &'static str,
    pub retry_after_ms: Option<u64>,
}
impl From<&'static str> for Failure {
    fn from(code: &'static str) -> Self {
        Self {
            code,
            retry_after_ms: None,
        }
    }
}
pub trait CommRelayClient: Send {
    fn status(&self) -> Result<Status, Failure>;
    fn characters(&self) -> Result<Catalogue, Failure>;
    fn address(&self, address: &Address) -> Result<(), Failure>;
}
pub trait Connection: Send + Sync {
    fn load(&self) -> Settings;
    fn save(&self, settings: &Settings, token: &str) -> Result<(), Failure>;
    fn connect(&self, settings: &Settings) -> Result<Box<dyn CommRelayClient>, Failure>;
}

#[derive(Clone, Serialize)]
pub struct Entry {
    pub heard_name: Option<String>,
    pub source_event_id: Option<u64>,
    pub id: String,
    pub name: String,
    pub text: String,
    pub state: &'static str,
    pub error: Option<Failure>,
}
#[derive(Default, Clone, Serialize)]
pub struct Snapshot {
    pub settings: Settings,
    pub connected: bool,
    pub ready: bool,
    pub checking: bool,
    pub muted: bool,
    pub state: String,
    pub synced: Option<u64>,
    pub characters: Vec<Character>,
    pub error: Option<Failure>,
    pub entries: Vec<Entry>,
}
struct Pending {
    address: Address,
    at: Instant,
    epoch: u64,
}
struct State {
    matcher: Box<dyn CharacterNameMatcher>,
    view: Snapshot,
    revision: Option<String>,
    limits: Limits,
    epoch: u64,
    changed: Instant,
    pending: Option<Pending>,
    refresh: bool,
    check: bool,
    stop: bool,
    last_id: u64,
    cooldown: Option<Instant>,
}
impl State {
    fn update(&mut self, id: &str, state: &'static str, error: Option<Failure>) {
        if let Some(e) = self.view.entries.iter_mut().find(|e| e.id == id) {
            e.state = state;
            e.error = error.clone();
        }
        if error.is_some() {
            self.view.error = error;
        }
    }
    fn invalidate(&mut self) {
        self.epoch += 1;
        self.changed = Instant::now();
        self.pending = None;
        for e in &mut self.view.entries {
            if matches!(e.state, "recognized" | "sending") {
                e.state = "cancelled";
            }
        }
    }
}

pub struct Dialogue {
    state: Arc<Mutex<State>>,
    store: Arc<dyn Connection>,
    writing: Mutex<()>,
    wake: mpsc::SyncSender<()>,
    worker: Mutex<Option<JoinHandle<()>>>,
}
impl Dialogue {
    pub fn start(
        store: Arc<dyn Connection>,
        voice: Arc<AtomicBool>,
        matcher: Box<dyn CharacterNameMatcher>,
    ) -> Self {
        let settings = store.load();
        let state = Arc::new(Mutex::new(State {
            matcher,
            check: settings.enabled,
            view: Snapshot {
                settings,
                ..Default::default()
            },
            revision: None,
            limits: Limits::default(),
            epoch: 0,
            changed: Instant::now(),
            pending: None,
            refresh: false,
            stop: false,
            last_id: 0,
            cooldown: None,
        }));
        let (wake, rx) = mpsc::sync_channel(1);
        let worker = worker::spawn(state.clone(), store.clone(), voice, rx);
        Self {
            state,
            store,
            writing: Mutex::new(()),
            wake,
            worker: Mutex::new(Some(worker)),
        }
    }
    pub fn operator_state(&self) -> (bool, bool, bool, bool) {
        let s = self.state.lock().unwrap();
        (
            s.view.settings.enabled,
            s.view.connected,
            s.view.ready,
            s.view.muted,
        )
    }
    pub fn snapshot(&self) -> Snapshot {
        self.state.lock().unwrap().view.clone()
    }
    pub fn cancel(&self) {
        self.state.lock().unwrap().invalidate();
    }
    pub fn mute(&self, muted: bool) {
        let mut s = self.state.lock().unwrap();
        s.invalidate();
        s.view.muted = muted;
    }
    pub fn check(&self, refresh: bool) {
        let mut s = self.state.lock().unwrap();
        s.view.checking = s.view.settings.enabled;
        s.refresh |= refresh;
        s.check = true;
        let _ = self.wake.try_send(());
    }
    pub fn configure(&self, settings: Settings, token: String) -> Result<(), Failure> {
        let _writer = self.writing.lock().unwrap();
        if settings.keyword.len() > 128 || !settings.keyword.chars().any(char::is_alphanumeric) {
            return Err("keyword".into());
        }
        self.store.save(&settings, token.trim())?;
        let mut s = self.state.lock().unwrap();
        s.invalidate();
        let muted = s.view.muted;
        s.view = Snapshot {
            settings,
            muted,
            ..Default::default()
        };
        s.matcher.prepare(&[]);
        s.revision = None;
        s.check = true;
        let _ = self.wake.try_send(());
        Ok(())
    }

    /// True consumes the final, including explicit addresses that cannot be sent.
    pub(crate) fn consume(
        &self,
        text: &str,
        (id, source_event_id): (Option<u64>, Option<u64>),
        queued: Option<Instant>,
        preview: bool,
        voice: bool,
        game: impl FnOnce(usize) -> bool,
    ) -> bool {
        let mut s = self.state.lock().unwrap();
        if s.stop {
            return true;
        }
        if !s.view.settings.enabled {
            return false;
        }
        if let Some(id) = id {
            if id <= s.last_id {
                return true;
            }
            s.last_id = id;
        }
        let Some(target) = routing::identify(
            &s.view.settings,
            &s.view.characters,
            s.matcher.as_ref(),
            text,
        ) else {
            return false;
        };
        if !target.explicit && !target.ambiguous && game(target.question.split_whitespace().count())
        {
            return false;
        }
        if !voice || queued.is_some_and(|t| t < s.changed) {
            return true;
        }
        let error = if target.ambiguous {
            Some("ambiguous")
        } else if target.person.is_none() {
            Some("unknown")
        } else if target.question.is_empty()
            || (s.limits.input_max_chars > 0
                && target.question.chars().count() > s.limits.input_max_chars)
        {
            Some("invalid_text")
        } else {
            None
        };
        let person = target.person;
        let address = Address {
            request_id: uuid::Uuid::new_v4().to_string(),
            character_id: person.map_or_else(String::new, |p| p.id.clone()),
            text: target.question.into(),
        };
        let entry = Entry {
            heard_name: target.heard_name.map(str::to_owned),
            source_event_id,
            id: address.request_id.clone(),
            name: person.map_or_else(String::new, |p| p.name.clone()),
            text: address.text.clone(),
            state: "recognized",
            error: None,
        };
        s.view.entries.push(entry);
        if s.view.entries.len() > 32 {
            s.view.entries.remove(0);
        }
        let key = &address.request_id;
        if s.revision.is_none() && !s.view.ready {
            let reason = s.view.error.clone().unwrap_or_else(|| "unavailable".into());
            s.update(key, "unavailable", Some(reason));
        } else if let Some(code) = error {
            s.update(key, "rejected", Some(code.into()));
        } else if preview {
            s.update(key, "preview", None);
        } else if s.view.muted {
            s.update(key, "muted", None);
        } else if !s.view.ready {
            let error = match s.view.state.as_str() {
                "paused" => "paused".into(),
                "no_characters" => "no_characters".into(),
                "provider_backoff" => "provider_backoff".into(),
                "not_configured" => "not_configured".into(),
                _ => s.view.error.clone().unwrap_or_else(|| "unavailable".into()),
            };
            s.update(key, "unavailable", Some(error));
        } else if let Some(wait) = s
            .cooldown
            .and_then(|t| t.checked_duration_since(Instant::now()))
        {
            s.update(
                key,
                "rejected",
                Some(Failure {
                    code: "cooldown",
                    retry_after_ms: Some(wait.as_millis() as u64),
                }),
            );
        } else if s.pending.is_some() {
            s.update(key, "rejected", Some("queue_full".into()));
        } else {
            s.pending = Some(Pending {
                address,
                at: queued.unwrap_or_else(Instant::now),
                epoch: s.epoch,
            });
            let _ = self.wake.try_send(());
        }
        true
    }
    pub fn shutdown(&self) {
        {
            let mut s = self.state.lock().unwrap();
            s.stop = true;
            s.invalidate();
        }
        let _ = self.wake.try_send(());
        if let Some(worker) = self.worker.lock().unwrap().take() {
            let _ = worker.join();
        }
    }
}

impl Drop for Dialogue {
    fn drop(&mut self) {
        self.shutdown();
    }
}
