use super::*;

const POLL: Duration = Duration::from_secs(15);
const TTL: Duration = Duration::from_secs(2);

pub(super) fn spawn(
    shared: Arc<Mutex<State>>,
    store: Arc<dyn Connection>,
    voice: Arc<AtomicBool>,
    rx: mpsc::Receiver<()>,
) -> JoinHandle<()> {
    std::thread::Builder::new()
        .name("comm-relay".into())
        .spawn(move || {
            let mut next = Instant::now();
            let mut client = None;
            loop {
                let mut s = shared.lock().unwrap();
                if s.stop {
                    break;
                }
                if !s.view.settings.enabled {
                    client = None;
                    drop(s);
                    if rx.recv().is_err() {
                        break;
                    }
                    continue;
                }
                if s.check || Instant::now() >= next {
                    s.check = false;
                    let revision = if std::mem::take(&mut s.refresh) {
                        None
                    } else {
                        s.revision.clone()
                    };
                    let settings = s.view.settings.clone();
                    let epoch = s.epoch;
                    if revision.is_none() {
                        client = None;
                    }
                    drop(s);
                    let result = synchronize(
                        &shared,
                        epoch,
                        &mut client,
                        store.as_ref(),
                        &settings,
                        revision,
                    );
                    let mut s = shared.lock().unwrap();
                    if s.epoch != epoch {
                        s.check = true;
                        continue;
                    }
                    next = Instant::now() + POLL;
                    s.view.checking = s.check;
                    match result {
                        Ok((status, catalogue)) => apply_status(&mut s, status, catalogue),
                        Err(e) => {
                            client = None;
                            offline(&mut s, e);
                        }
                    }
                    continue;
                }
                let Some(job) = s.pending.take() else {
                    drop(s);
                    let _ = rx.recv_timeout(next.saturating_duration_since(Instant::now()));
                    continue;
                };
                drop(s);
                deliver(&shared, client.as_deref(), &voice, job);
            }
        })
        .expect("CommRelay worker")
}

fn synchronize(
    shared: &Mutex<State>,
    epoch: u64,
    client: &mut Option<Box<dyn CommRelayClient>>,
    store: &dyn Connection,
    settings: &Settings,
    revision: Option<String>,
) -> Result<(Status, Option<Catalogue>), Failure> {
    if client.is_none() {
        *client = Some(store.connect(settings)?);
    }
    let c = client.as_deref().ok_or("unavailable")?;
    if shared.lock().unwrap().epoch != epoch {
        return Err("cancelled".into());
    }
    let status = c.status()?;
    if status.api_version != 1
        || status.application != "comm-relay"
        || !status
            .capabilities
            .iter()
            .any(|c| c == "character_dialogue")
    {
        return Err("incompatible".into());
    }
    if shared.lock().unwrap().epoch != epoch {
        return Err("cancelled".into());
    }
    let catalogue = if revision.as_ref() != Some(&status.characters_revision) {
        Some(c.characters()?)
    } else {
        None
    };

    Ok((status, catalogue))
}
fn apply_status(s: &mut State, status: Status, catalogue: Option<Catalogue>) {
    s.view.connected = true;
    s.view.ready = status.ready && status.state == "ready";
    s.view.state = status.state;
    s.limits = status.limits;
    s.view.error = None;
    if let Some(cat) = catalogue {
        s.revision = Some(cat.revision);
        s.view.characters = cat
            .characters
            .into_iter()
            .filter(|p| p.capabilities.iter().any(|v| v == "dialogue"))
            .collect();
        s.matcher.prepare(&s.view.characters);
        s.view.synced = Some(
            std::time::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_secs(),
        );
    }
}
fn deliver(
    shared: &Mutex<State>,
    client: Option<&dyn CommRelayClient>,
    voice: &AtomicBool,
    job: Pending,
) {
    let mut s = shared.lock().unwrap();
    let id = &job.address.request_id;
    let valid = |s: &State| {
        s.epoch == job.epoch
            && s.view.ready
            && !s.view.muted
            && voice.load(Ordering::SeqCst)
            && job.at.elapsed() < TTL
            && s.view
                .characters
                .iter()
                .any(|p| p.id == job.address.character_id)
    };
    if !valid(&s) || s.cooldown.is_some_and(|t| t > Instant::now()) {
        s.update(id, "cancelled", None);
        return;
    }
    let Some(c) = client else {
        s.update(id, "unavailable", None);
        return;
    };
    s.update(id, "sending", None);
    drop(s);
    let mut result = c.address(&job.address);
    if matches!(&result, Err(e) if e.code == "timeout") && valid(&shared.lock().unwrap()) {
        result = c.address(&job.address);
    }
    let mut s = shared.lock().unwrap();
    if s.epoch != job.epoch {
        return;
    }
    match result {
        Ok(()) => {
            s.update(id, "accepted", None);
            s.view.error = None;
            s.cooldown = Some(
                Instant::now() + Duration::from_secs(s.limits.cooldown_seconds.clamp(1, 3600)),
            );
        }
        Err(e) => {
            if let Some(ms) = e.retry_after_ms {
                s.cooldown = Instant::now().checked_add(Duration::from_millis(ms));
            }
            if e.code == "character_unavailable" {
                s.refresh = true;
                s.check = true;
            }
            if matches!(
                e.code,
                "offline"
                    | "timeout"
                    | "invalid_token"
                    | "integration_disabled"
                    | "local_only"
                    | "unavailable"
                    | "incompatible"
            ) {
                offline(&mut s, e.clone());
                s.update(id, "unavailable", Some(e));
            } else {
                if matches!(e.code, "paused" | "provider_unavailable") {
                    s.view.ready = false;
                    s.view.state = e.code.into();
                }
                s.update(id, "rejected", Some(e));
            }
        }
    }
}
fn offline(s: &mut State, e: Failure) {
    s.view.ready = false;
    s.view.connected = !matches!(
        e.code,
        "offline" | "timeout" | "credentials" | "endpoint" | "missing_token"
    );
    s.view.state.clear();
    s.view.error = Some(e.clone());
    if let Some(p) = s.pending.take() {
        s.update(&p.address.request_id, "unavailable", Some(e));
    }
}
