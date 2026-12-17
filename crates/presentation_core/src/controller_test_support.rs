#![cfg(test)]

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use mech_comm_application::dto::AppConfig;
use mech_comm_application::ports::{
    AudioCapture, Clock, CommandAnalyzer, EventSink, IdentityProfileComposition,
    KeyboardController, MemoryConfigRepository, NoopRiskySettingsExecutor,
    NoopSystemCommandEffects, ProfileRepository, SttEngine, VoiceActivityDetector,
};
use mech_comm_application::use_cases::{
    ExecuteCommandOptions, ExecuteCommandUseCase, LoadProfileUseCase, ProfileBuffers,
    SettingsUseCase, StartListeningUseCase, StopListeningUseCase,
};
use mech_comm_domain::VadResult;
use mech_comm_domain::{AppResult, AudioCaptureMetrics, AudioChunk, RecognitionResult};

use crate::app_view_state::{ApplyJob, SharedViewState};
use crate::controller::{UiController, UiDependencies};

struct NoopKeyboard;

impl KeyboardController for NoopKeyboard {
    fn tap(&self, _key: &str) -> AppResult<()> {
        Ok(())
    }
    fn press(&self, _key: &str) -> AppResult<()> {
        Ok(())
    }
    fn release(&self, _key: &str) -> AppResult<()> {
        Ok(())
    }
    fn combo(&self, _keys: &[String]) -> AppResult<()> {
        Ok(())
    }
    fn hold(&self, _key: &str, _duration_ms: u64) -> AppResult<()> {
        Ok(())
    }
}

struct NoopAnalyzer;

impl CommandAnalyzer for NoopAnalyzer {
    fn analyze(&self, _words: &[String]) -> Vec<mech_comm_domain::RecognizedCommand> {
        vec![]
    }
}

struct EmptyProfileRepo;

impl ProfileRepository for EmptyProfileRepo {
    fn load_profile(&self, _name: &str) -> AppResult<Vec<mech_comm_domain::CommandSchema>> {
        Ok(vec![])
    }
    fn list_profiles(&self) -> AppResult<Vec<String>> {
        Ok(vec![])
    }
    fn save_profile(
        &self,
        _name: &str,
        _schemas: &[mech_comm_domain::CommandSchema],
    ) -> AppResult<()> {
        Ok(())
    }
}

struct NoopStt;

impl SttEngine for NoopStt {
    fn start_streaming(
        &mut self,
        _on_result: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
    ) -> AppResult<()> {
        Ok(())
    }
    fn process_audio(&mut self, _chunk: AudioChunk) -> AppResult<()> {
        Ok(())
    }
    fn finalize_utterance(&mut self) -> AppResult<()> {
        Ok(())
    }
    fn stop_streaming(&mut self) -> AppResult<()> {
        Ok(())
    }
    fn is_streaming(&self) -> bool {
        false
    }
    fn set_command_grammar_phrases(&mut self, _phrases: Vec<String>) -> AppResult<()> {
        Ok(())
    }
}

struct FixedClock(u64);

impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        self.0
    }
}

struct IdleVad;

impl VoiceActivityDetector for IdleVad {
    fn process_chunk(&mut self, _chunk: &AudioChunk) -> Vec<VadResult> {
        vec![]
    }
    fn reset(&mut self) {}
}

struct IdleAudio;

impl AudioCapture for IdleAudio {
    fn start(&mut self, _on_audio: Box<dyn FnMut(AudioChunk) + Send + 'static>) -> AppResult<()> {
        Ok(())
    }
    fn stop(&mut self) -> AppResult<()> {
        Ok(())
    }
    fn set_device(&mut self, _device: Option<u32>) -> AppResult<()> {
        Ok(())
    }
    fn list_devices(&self) -> AppResult<Vec<mech_comm_domain::AudioDevice>> {
        Ok(vec![])
    }
    fn is_listening(&self) -> bool {
        false
    }
    fn metrics(&self) -> AudioCaptureMetrics {
        AudioCaptureMetrics::default()
    }
}

struct RecordingSink;

impl EventSink for RecordingSink {
    fn emit(&self, _event: mech_comm_application::dto::PipelineEvent) {}
}

pub(crate) fn test_controller(view_state: Arc<SharedViewState>) -> UiController {
    test_controller_with_apply_job(view_state, ApplyJob::default())
}

pub(crate) fn test_controller_with_audio(
    view_state: Arc<SharedViewState>,
    audio: Arc<Mutex<dyn AudioCapture>>,
) -> UiController {
    test_controller_with_parts(view_state, ApplyJob::default(), audio)
}

pub(crate) fn test_controller_with_apply_job(
    view_state: Arc<SharedViewState>,
    apply_job: ApplyJob,
) -> UiController {
    let audio: Arc<Mutex<dyn AudioCapture>> = Arc::new(Mutex::new(IdleAudio));
    test_controller_with_parts(view_state, apply_job, audio)
}

pub(crate) fn test_controller_with_downloader(
    view_state: Arc<SharedViewState>,
    downloader: Arc<dyn mech_comm_application::ports::ModelDownloader>,
) -> UiController {
    let mut controller = test_controller(view_state);
    controller.set_model_downloader_for_test(downloader);
    controller
}

fn test_controller_with_parts(
    view_state: Arc<SharedViewState>,
    apply_job: ApplyJob,
    audio: Arc<Mutex<dyn AudioCapture>>,
) -> UiController {
    test_controller_with_services(view_state, apply_job, audio, Arc::new(NoopAnalyzer))
}

pub(crate) fn test_controller_with_analyzer(
    view_state: Arc<SharedViewState>,
    analyzer: Arc<dyn CommandAnalyzer>,
) -> UiController {
    test_controller_with_services(
        view_state,
        ApplyJob::default(),
        Arc::new(Mutex::new(IdleAudio)),
        analyzer,
    )
}

fn test_controller_with_services(
    view_state: Arc<SharedViewState>,
    apply_job: ApplyJob,
    audio: Arc<Mutex<dyn AudioCapture>>,
    analyzer: Arc<dyn CommandAnalyzer>,
) -> UiController {
    let sink = Arc::new(RecordingSink);
    let stt: Arc<Mutex<Box<dyn SttEngine>>> = Arc::new(Mutex::new(Box::new(NoopStt)));
    let settings = Arc::new(SettingsUseCase::new(
        Arc::new(MemoryConfigRepository::new(AppConfig::default())),
        Arc::new(NoopRiskySettingsExecutor),
        AppConfig::default(),
    ));
    let load_profile_uc = Arc::new(LoadProfileUseCase::new(
        Arc::new(EmptyProfileRepo),
        Arc::new(IdentityProfileComposition),
        ProfileBuffers {
            schemas: Arc::new(RwLock::new(vec![])),
            command_nodes: Arc::new(RwLock::new(vec![])),
        },
        stt.clone(),
    ));
    let voice_input_enabled = Arc::new(AtomicBool::new(true));
    let execute_uc = Arc::new(ExecuteCommandUseCase::new(
        Arc::new(NoopKeyboard),
        analyzer,
        sink.clone(),
        Arc::new(RwLock::new(vec![])),
        ExecuteCommandOptions::default(),
        voice_input_enabled.clone(),
        Arc::new(NoopSystemCommandEffects),
    ));
    let vad: Arc<Mutex<Box<dyn VoiceActivityDetector>>> = Arc::new(Mutex::new(Box::new(IdleVad)));
    let stop_uc = Arc::new(StopListeningUseCase::new(
        audio.clone(),
        stt.clone(),
        sink.clone(),
    ));
    let start_uc = Arc::new(StartListeningUseCase::new(
        audio.clone(),
        vad,
        stt.clone(),
        sink.clone(),
        Arc::new(FixedClock(0)),
    ));

    UiController::new(UiDependencies {
        start_uc,
        stop_uc,
        execute_uc,
        event_sink: sink,
        audio,
        load_profile_uc,
        view_state,
        voice_input_enabled,
        settings,
        apply_job,
        model_downloader: None,
    })
}

#[test]
fn dialogue_consumes_one_final_and_keeps_stt_private_even_after_disable() {
    use crate::controller::{spawn_event_processor, ChannelEventSink};
    use mech_comm_application::{dialogue::*, dto::PipelineEvent};
    struct Offline;
    impl CharacterNameMatcher for Offline {
        fn prepare(&mut self, _: &[Character]) {}
        fn find(&self, _: &str, _: NameAccuracy) -> Option<NameMatch> {
            None
        }
    }
    impl Connection for Offline {
        fn load(&self) -> Settings {
            Settings {
                enabled: true,
                ..Default::default()
            }
        }
        fn save(&self, _: &Settings, _: &str) -> Result<(), Failure> {
            Ok(())
        }
        fn connect(&self, _: &Settings) -> Result<Box<dyn CommRelayClient>, Failure> {
            Err("offline".into())
        }
    }
    let view = Arc::new(SharedViewState::default());
    let mut controller = test_controller(view.clone());
    let execute = &mut controller.deps.execute_uc;
    Arc::get_mut(execute).unwrap().dialogue = Some(Dialogue::start(
        Arc::new(Offline),
        Arc::new(AtomicBool::new(true)),
        Box::new(Offline),
    ));
    execute.finish_profile_load(true);
    let (rx, tx) = ChannelEventSink::create();
    spawn_event_processor(rx, view.clone(), execute.clone());
    let text = "Связь, Джейк, вопрос";
    tx.emit_traced(PipelineEvent::PartialText { text: text.into() }, Some(1));
    for _ in 0..2 {
        tx.emit_traced(
            PipelineEvent::FinalText {
                text: text.into(),
                latency_ms: 0,
            },
            Some(2),
        );
    }
    let d = controller.dialogue().unwrap();
    let start = std::time::Instant::now();
    while d.snapshot().entries.is_empty() || view.read().unwrap().events.len() < 3 {
        assert!(start.elapsed() < std::time::Duration::from_secs(2));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(d.snapshot().entries.len(), 1);
    assert_eq!(
        d.snapshot().entries[0].source_event_id,
        Some(view.read().unwrap().events[1].id)
    );
    d.configure(Settings::default(), String::new()).unwrap();
    assert!(controller.obs_dock_snapshot().events.is_empty());
}
