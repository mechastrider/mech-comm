use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use mech_comm_domain::{AppResult, CommandAction, CommandSchema, RecognizedCommand};
use tracing::{info, warn};

use crate::dto::{CommandExecution, DiagnosticEvent, PipelineEvent};
use crate::ports::{
    CommandAnalyzer, EventSink, KeyboardController, NoopRuntimeDiagnostics, RuntimeDiagnostics,
    SystemCommandEffects,
};

pub struct ExecuteCommandUseCase {
    pub dialogue: Option<crate::dialogue::Dialogue>,
    keyboard: Arc<dyn KeyboardController>,
    analyzer: Arc<dyn CommandAnalyzer>,
    event_sink: Arc<dyn EventSink>,
    schemas: Arc<RwLock<Vec<CommandSchema>>>,
    min_confidence: f32,
    voice_input_enabled: Arc<AtomicBool>,
    system_effects: Arc<dyn SystemCommandEffects>,
    diagnostics: Arc<dyn RuntimeDiagnostics>,
    profile_suspended: AtomicBool,
    profile_access: RwLock<()>,
    preview_only: AtomicBool,
    accept_finals_after: RwLock<Option<Instant>>,
}

#[derive(Debug, Clone, Copy)]
pub struct ExecuteCommandOptions {
    pub min_confidence: f32,
}

impl ExecuteCommandOptions {
    pub fn new(min_confidence: f32) -> Self {
        Self { min_confidence }
    }
}

impl Default for ExecuteCommandOptions {
    fn default() -> Self {
        Self {
            min_confidence: 0.5,
        }
    }
}

impl ExecuteCommandUseCase {
    pub fn new(
        keyboard: Arc<dyn KeyboardController>,
        analyzer: Arc<dyn CommandAnalyzer>,
        event_sink: Arc<dyn EventSink>,
        schemas: Arc<RwLock<Vec<CommandSchema>>>,
        options: ExecuteCommandOptions,
        voice_input_enabled: Arc<AtomicBool>,
        system_effects: Arc<dyn SystemCommandEffects>,
    ) -> Self {
        Self {
            dialogue: None,
            keyboard,
            analyzer,
            event_sink,
            schemas,
            min_confidence: options.min_confidence,
            voice_input_enabled,
            system_effects,
            diagnostics: Arc::new(NoopRuntimeDiagnostics),
            profile_suspended: AtomicBool::new(false),
            profile_access: RwLock::new(()),
            preview_only: AtomicBool::new(false),
            accept_finals_after: RwLock::new(None),
        }
    }

    pub fn with_diagnostics(mut self, diagnostics: Arc<dyn RuntimeDiagnostics>) -> Self {
        self.diagnostics = diagnostics;
        self
    }

    pub fn with_dialogue(
        mut self,
        store: Arc<dyn crate::dialogue::Connection>,
        matcher: Box<dyn crate::dialogue::CharacterNameMatcher>,
    ) -> Self {
        self.dialogue = Some(crate::dialogue::Dialogue::start(
            store,
            self.voice_input_enabled.clone(),
            matcher,
        ));
        self
    }
    pub fn cancel_dialogue(&self) {
        if let Some(d) = &self.dialogue {
            d.cancel();
        }
    }
    pub fn pause_for_profile(&self) {
        self.profile_suspended.store(true, Ordering::SeqCst);
        self.cancel_dialogue();
    }

    pub fn finish_profile_load(&self, ready: bool) {
        *self
            .accept_finals_after
            .write()
            .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        self.profile_suspended.store(!ready, Ordering::SeqCst);
    }

    /// Serialize mode changes with complete utterances, including compound actions.
    pub fn set_preview_only(&self, enabled: bool) {
        let _access = self
            .profile_access
            .write()
            .unwrap_or_else(|e| e.into_inner());
        self.cancel_dialogue();
        if self.preview_only.swap(enabled, Ordering::SeqCst) && !enabled {
            *self
                .accept_finals_after
                .write()
                .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        }
    }

    pub fn prepare_profile(
        &self,
        nodes: &[mech_comm_domain::CommandNode],
    ) -> AppResult<Box<dyn crate::ports::command_analyzer::PreparedCommandIndex>> {
        self.analyzer.prepare_profile(nodes)
    }

    pub fn commit_profile(&self, commit: impl FnOnce() -> AppResult<()>) -> AppResult<()> {
        let _access = self
            .profile_access
            .write()
            .unwrap_or_else(|e| e.into_inner());
        commit()
    }

    pub fn execute(&self, text: &str) -> AppResult<Vec<CommandExecution>> {
        self.execute_traced(text, None, None)
    }

    pub fn execute_traced(
        &self,
        text: &str,
        utterance_id: Option<u64>,
        final_enqueued_at: Option<Instant>,
    ) -> AppResult<Vec<CommandExecution>> {
        self.execute_final(text, utterance_id, final_enqueued_at, None)
    }

    pub fn execute_final(
        &self,
        text: &str,
        utterance_id: Option<u64>,
        final_enqueued_at: Option<Instant>,
        source_event_id: Option<u64>,
    ) -> AppResult<Vec<CommandExecution>> {
        if self.profile_suspended.load(Ordering::SeqCst) {
            return Ok(Vec::new());
        }
        let _access = self
            .profile_access
            .read()
            .unwrap_or_else(|e| e.into_inner());
        if self.profile_suspended.load(Ordering::SeqCst)
            || final_enqueued_at
                .zip(
                    *self
                        .accept_finals_after
                        .read()
                        .unwrap_or_else(|e| e.into_inner()),
                )
                .is_some_and(|(queued, cutoff)| queued <= cutoff)
        {
            return Ok(Vec::new());
        }
        let total_started = Instant::now();
        let final_to_analysis_ms = final_enqueued_at.map(|at| at.elapsed().as_millis() as u64);
        let words: Vec<String> = text.split_whitespace().map(String::from).collect();
        let compound_started = Instant::now();
        let analysis = self.analyzer.analyze_all(&words);
        let compounds = self.filter_overlapping_compounds(analysis.compound);
        let compound_us = compound_started.elapsed().as_micros() as u64;
        let compound_spans: Vec<(usize, usize)> = compounds.iter().map(|c| c.word_span).collect();

        let flat_started = Instant::now();
        let flat_filtered: Vec<RecognizedCommand> = analysis
            .flat
            .into_iter()
            .filter(|r| match r.word_span {
                None => true,
                Some(span) => !compound_spans.iter().any(|cs| spans_overlap(span, *cs)),
            })
            .collect();
        let flat_us = flat_started.elapsed().as_micros() as u64;

        if let Some(d) = &self.dialogue {
            let game = |remaining: usize| {
                if remaining == 0 || remaining >= words.len() {
                    return false;
                }
                let threshold = self.min_confidence.max(0.85);
                let mut covered = vec![false; words.len()];
                for (span, confident) in compounds
                    .iter()
                    .map(|c| {
                        (
                            Some(c.word_span),
                            c.matched_leaves.iter().all(|r| r.confidence >= threshold),
                        )
                    })
                    .chain(
                        flat_filtered
                            .iter()
                            .map(|r| (r.word_span, r.confidence >= threshold)),
                    )
                {
                    let Some((start, end)) = span else {
                        return false;
                    };
                    if !confident || start >= end || end > words.len() {
                        return false;
                    }
                    covered[start..end].fill(true);
                }
                covered[words.len() - remaining..].iter().all(|b| *b)
            };
            if d.consume(
                text,
                (utterance_id, source_event_id),
                final_enqueued_at,
                self.preview_only.load(Ordering::SeqCst),
                self.voice_input_enabled.load(Ordering::SeqCst),
                game,
            ) {
                return Ok(Vec::new());
            }
        }

        #[derive(Clone)]
        enum RunKind {
            Compound { leaves: Vec<RecognizedCommand> },
            Simple(RecognizedCommand),
        }

        let mut work: Vec<(usize, u8, RunKind)> = Vec::new();
        for c in &compounds {
            work.push((
                c.word_span.0,
                0,
                RunKind::Compound {
                    leaves: c.matched_leaves.clone(),
                },
            ));
        }
        for r in flat_filtered {
            let start = r.word_span.map(|s| s.0).unwrap_or(usize::MAX);
            work.push((start, 1, RunKind::Simple(r)));
        }
        work.sort_by(|(a, ka, _), (b, kb, _)| (a, ka).cmp(&(b, kb)));

        self.diagnostics
            .try_record(DiagnosticEvent::CommandAnalysis {
                utterance_id,
                word_count: words.len(),
                compound_us,
                flat_us,
                total_us: total_started.elapsed().as_micros() as u64,
                matched_count: work.len(),
                final_to_analysis_ms,
            });

        let schema_map = self.build_schema_map();
        let mut results = Vec::new();
        let mut need_delay = false;

        for (_, _, kind) in work {
            match kind {
                RunKind::Compound { leaves } => {
                    let compound_has_system = leaves.iter().any(|c| {
                        schema_map
                            .get(&c.schema_id)
                            .map(|s| matches!(s.action, CommandAction::SystemAction { .. }))
                            .unwrap_or(false)
                    });
                    for cmd in leaves {
                        if need_delay {
                            thread::sleep(Duration::from_millis(50));
                        }
                        self.execute_one_recognized(
                            &cmd,
                            &schema_map,
                            &mut results,
                            compound_has_system,
                            utterance_id,
                            final_enqueued_at,
                        );
                        need_delay = true;
                    }
                }
                RunKind::Simple(cmd) => {
                    if need_delay {
                        thread::sleep(Duration::from_millis(50));
                    }
                    self.execute_one_recognized(
                        &cmd,
                        &schema_map,
                        &mut results,
                        false,
                        utterance_id,
                        final_enqueued_at,
                    );
                    need_delay = true;
                }
            }
        }

        Ok(results)
    }

    fn filter_overlapping_compounds(
        &self,
        compounds: Vec<mech_comm_domain::CompoundRecognizedCommand>,
    ) -> Vec<mech_comm_domain::CompoundRecognizedCommand> {
        let mut ranked = compounds;
        ranked.sort_by(|a, b| {
            b.total_confidence
                .partial_cmp(&a.total_confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    let a_len = a.word_span.1.saturating_sub(a.word_span.0);
                    let b_len = b.word_span.1.saturating_sub(b.word_span.0);
                    b_len.cmp(&a_len)
                })
                .then_with(|| a.word_span.0.cmp(&b.word_span.0))
        });

        let mut selected: Vec<mech_comm_domain::CompoundRecognizedCommand> = Vec::new();
        for candidate in ranked {
            if selected
                .iter()
                .any(|picked| spans_overlap(candidate.word_span, picked.word_span))
            {
                continue;
            }
            selected.push(candidate);
        }
        selected.sort_by_key(|c| c.word_span.0);
        selected
    }

    fn execute_one_recognized(
        &self,
        cmd: &RecognizedCommand,
        schema_map: &HashMap<String, CommandSchema>,
        results: &mut Vec<CommandExecution>,
        compound_contains_any_system: bool,
        utterance_id: Option<u64>,
        final_enqueued_at: Option<Instant>,
    ) {
        if self.profile_suspended.load(Ordering::SeqCst) || cmd.confidence < self.min_confidence {
            return;
        }

        let Some(schema) = schema_map.get(&cmd.schema_id) else {
            warn!(schema_id = %cmd.schema_id, "schema not found for recognized command");
            self.event_sink.emit_traced(
                PipelineEvent::Error {
                    source: "execute_command".into(),
                    context: format!("schema not found: {}", cmd.schema_id),
                },
                utterance_id,
            );
            return;
        };

        let is_system = matches!(schema.action, CommandAction::SystemAction { .. });
        let voice_on = self.voice_input_enabled.load(Ordering::Relaxed);
        let preview = self.preview_only.load(Ordering::SeqCst);
        if preview || !leaf_should_run(is_system, compound_contains_any_system, voice_on) {
            if preview || is_blocked_by_mute(is_system, compound_contains_any_system, voice_on) {
                self.event_sink.emit_traced(
                    PipelineEvent::CommandBlocked {
                        schema_id: cmd.schema_id.clone(),
                        confidence: cmd.confidence,
                        source_text: cmd.source_text.clone(),
                        word_span: cmd.word_span,
                    },
                    utterance_id,
                );
            }
            return;
        }

        let action = schema.action.clone();
        let final_to_keyboard_ms = final_enqueued_at.map(|at| at.elapsed().as_millis() as u64);
        let keyboard_started = Instant::now();
        let success = self.execute_action(&action);
        self.diagnostics
            .try_record(DiagnosticEvent::KeyboardDispatch {
                utterance_id,
                schema_id: cmd.schema_id.clone(),
                action_kind: action_kind(&action).into(),
                final_to_keyboard_ms,
                call_us: keyboard_started.elapsed().as_micros() as u64,
                success,
            });

        if success {
            info!(schema_id = %cmd.schema_id, "command executed");
            self.event_sink.emit_traced(
                PipelineEvent::CommandExecuted {
                    schema_id: cmd.schema_id.clone(),
                    action: format!("{:?}", action),
                },
                utterance_id,
            );
        } else {
            warn!(schema_id = %cmd.schema_id, "keyboard action failed");
            self.event_sink.emit_traced(
                PipelineEvent::Error {
                    source: "keyboard".into(),
                    context: format!("failed to execute action for {}", cmd.schema_id),
                },
                utterance_id,
            );
        }

        results.push(CommandExecution {
            schema_id: cmd.schema_id.clone(),
            action,
            success,
        });
    }

    fn build_schema_map(&self) -> HashMap<String, CommandSchema> {
        let schemas = self.schemas.read().unwrap();
        schemas.iter().map(|s| (s.id.clone(), s.clone())).collect()
    }

    fn execute_action(&self, action: &CommandAction) -> bool {
        match action {
            CommandAction::KeyPress { key } => self.keyboard.tap(key).is_ok(),
            CommandAction::KeyHold { key, duration_ms } => {
                self.keyboard.hold(key, *duration_ms).is_ok()
            }
            CommandAction::Combo { keys } => self.keyboard.combo(keys).is_ok(),
            CommandAction::SystemAction { name } => {
                if matches!(
                    name.as_str(),
                    "mute_comms" | "disable_microphone" | "unmute_comms"
                ) {
                    self.cancel_dialogue();
                }
                let ok = self.system_effects.dispatch(name);
                if ok {
                    info!(action = %name, "system action dispatched");
                } else {
                    warn!(action = %name, "unknown or failed system action");
                }
                ok
            }
        }
    }
}

/// Mirrors Python `MainWindowController`: system leaves always run; keyboard runs only if voice is on;
/// if a compound match includes any system leaf, keyboard leaves in that compound are skipped.
fn leaf_should_run(is_system: bool, compound_contains_any_system: bool, voice_on: bool) -> bool {
    if is_system {
        return true;
    }
    if compound_contains_any_system {
        return false;
    }
    voice_on
}

fn is_blocked_by_mute(is_system: bool, compound_contains_any_system: bool, voice_on: bool) -> bool {
    !is_system && !compound_contains_any_system && !voice_on
}

fn action_kind(action: &CommandAction) -> &'static str {
    match action {
        CommandAction::KeyPress { .. } => "key_press",
        CommandAction::KeyHold { .. } => "key_hold",
        CommandAction::Combo { .. } => "combo",
        CommandAction::SystemAction { .. } => "system_action",
    }
}

fn spans_overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::CommandExecutionGateConfig;
    use crate::ports::GatedCommandAnalyzer;
    use crate::ports::{NoopSystemCommandEffects, SystemCommandEffects};
    use mech_comm_domain::{CompoundRecognizedCommand, RecognizedCommand};
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    struct VecSink {
        events: Mutex<Vec<PipelineEvent>>,
    }

    impl VecSink {
        fn new() -> Self {
            Self {
                events: Mutex::new(Vec::new()),
            }
        }
        fn events(&self) -> Vec<PipelineEvent> {
            self.events.lock().unwrap().clone()
        }
    }

    impl EventSink for VecSink {
        fn emit(&self, event: PipelineEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    #[derive(Default)]
    struct VecDiagnostics {
        events: Mutex<Vec<DiagnosticEvent>>,
    }

    impl RuntimeDiagnostics for VecDiagnostics {
        fn try_record(&self, event: DiagnosticEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    struct FakeCommandAnalyzer {
        commands: Vec<RecognizedCommand>,
    }

    impl FakeCommandAnalyzer {
        fn new(commands: Vec<RecognizedCommand>) -> Self {
            Self { commands }
        }
    }

    impl CommandAnalyzer for FakeCommandAnalyzer {
        fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
            self.commands.clone()
        }
    }

    struct DualFakeAnalyzer {
        compounds: Vec<CompoundRecognizedCommand>,
        flat: Vec<RecognizedCommand>,
    }

    impl CommandAnalyzer for DualFakeAnalyzer {
        fn analyze(&self, _words: &[String]) -> Vec<RecognizedCommand> {
            self.flat.clone()
        }

        fn analyze_compound(&self, _words: &[String]) -> Vec<CompoundRecognizedCommand> {
            self.compounds.clone()
        }
    }

    struct FakeKeyboardController {
        taps: Mutex<Vec<String>>,
        holds: Mutex<Vec<(String, u64)>>,
        combos: Mutex<Vec<Vec<String>>>,
        fail_tap_keys: Mutex<Vec<String>>,
    }

    impl FakeKeyboardController {
        fn new() -> Self {
            Self {
                taps: Mutex::new(Vec::new()),
                holds: Mutex::new(Vec::new()),
                combos: Mutex::new(Vec::new()),
                fail_tap_keys: Mutex::new(Vec::new()),
            }
        }

        fn with_failing_tap(key: &str) -> Self {
            let s = Self::new();
            s.fail_tap_keys.lock().unwrap().push(key.to_string());
            s
        }

        fn taps(&self) -> Vec<String> {
            self.taps.lock().unwrap().clone()
        }

        fn holds(&self) -> Vec<(String, u64)> {
            self.holds.lock().unwrap().clone()
        }

        fn combos(&self) -> Vec<Vec<String>> {
            self.combos.lock().unwrap().clone()
        }
    }

    impl KeyboardController for FakeKeyboardController {
        fn tap(&self, key: &str) -> AppResult<()> {
            if self
                .fail_tap_keys
                .lock()
                .unwrap()
                .contains(&key.to_string())
            {
                return Err(mech_comm_domain::AppError::Keyboard {
                    msg: "tap failed".into(),
                });
            }
            self.taps.lock().unwrap().push(key.to_string());
            Ok(())
        }
        fn press(&self, _key: &str) -> AppResult<()> {
            Ok(())
        }
        fn release(&self, _key: &str) -> AppResult<()> {
            Ok(())
        }
        fn combo(&self, keys: &[String]) -> AppResult<()> {
            self.combos.lock().unwrap().push(keys.to_vec());
            Ok(())
        }
        fn hold(&self, key: &str, duration_ms: u64) -> AppResult<()> {
            self.holds
                .lock()
                .unwrap()
                .push((key.to_string(), duration_ms));
            Ok(())
        }
    }

    fn make_analyzer(commands: Vec<RecognizedCommand>) -> Arc<dyn CommandAnalyzer> {
        Arc::new(FakeCommandAnalyzer::new(commands))
    }

    fn make_keyboard() -> Arc<FakeKeyboardController> {
        Arc::new(FakeKeyboardController::new())
    }

    fn make_sink() -> Arc<VecSink> {
        Arc::new(VecSink::new())
    }

    fn make_schemas(schemas: Vec<CommandSchema>) -> Arc<RwLock<Vec<CommandSchema>>> {
        Arc::new(RwLock::new(schemas))
    }

    fn test_schemas() -> Vec<CommandSchema> {
        vec![
            CommandSchema::new(
                "fire",
                vec!["огонь".into()],
                CommandAction::key_press("f"),
                10,
                "Fire",
            )
            .unwrap(),
            CommandSchema::new(
                "reload",
                vec!["перезарядка".into()],
                CommandAction::key_hold("r", 500).unwrap(),
                10,
                "Reload",
            )
            .unwrap(),
            CommandSchema::new(
                "combo",
                vec!["комбо".into()],
                CommandAction::combo(vec!["ctrl".into(), "c".into()]).unwrap(),
                10,
                "Combo",
            )
            .unwrap(),
            CommandSchema::new(
                "toggle",
                vec!["переключить".into()],
                CommandAction::system_action("toggle_listening").unwrap(),
                10,
                "Toggle",
            )
            .unwrap(),
        ]
    }

    fn make_uc(
        keyboard: Arc<FakeKeyboardController>,
        analyzer: Arc<dyn CommandAnalyzer>,
        schemas: Vec<CommandSchema>,
    ) -> ExecuteCommandUseCase {
        ExecuteCommandUseCase::new(
            keyboard,
            analyzer,
            make_sink(),
            make_schemas(schemas),
            ExecuteCommandOptions::default(),
            Arc::new(AtomicBool::new(true)),
            Arc::new(NoopSystemCommandEffects),
        )
    }

    #[test]
    fn preview_reports_matches_without_keyboard_or_system_effects() {
        let keyboard = make_keyboard();
        let effects = Arc::new(RecordingSystemEffects::default());
        let sink = make_sink();
        let voice = Arc::new(AtomicBool::new(true));
        let uc = ExecuteCommandUseCase::new(
            keyboard.clone(),
            make_analyzer(vec![
                RecognizedCommand::new("toggle", 1.0, "переключить").unwrap(),
                RecognizedCommand::new("fire", 1.0, "огонь").unwrap(),
            ]),
            sink.clone(),
            make_schemas(test_schemas()),
            ExecuteCommandOptions::default(),
            voice.clone(),
            effects.clone(),
        );
        uc.set_preview_only(true);
        let queued = Instant::now();
        uc.execute("переключить огонь").unwrap();
        assert_eq!(
            sink.events()
                .iter()
                .filter(|e| matches!(e, PipelineEvent::CommandBlocked { .. }))
                .count(),
            2
        );
        uc.set_preview_only(false);
        uc.execute_traced("огонь", None, Some(queued)).unwrap();
        assert!(keyboard.taps().is_empty());
        assert!(effects.names().is_empty());
        assert!(voice.load(Ordering::SeqCst));
        uc.execute("переключить огонь").unwrap();
        assert_eq!(keyboard.taps(), ["f"]);
        assert_eq!(effects.names(), ["toggle_listening"]);
    }

    #[test]
    fn profile_pause_drops_queued_text_and_preserves_mute() {
        let keyboard = make_keyboard();
        let uc = make_uc(
            keyboard.clone(),
            make_analyzer(vec![RecognizedCommand::new("fire", 1.0, "огонь").unwrap()]),
            test_schemas(),
        );
        let stale = Instant::now();
        uc.pause_for_profile();
        assert!(uc.execute("огонь").unwrap().is_empty());
        uc.finish_profile_load(true);
        assert!(uc
            .execute_traced("огонь", Some(1), Some(stale))
            .unwrap()
            .is_empty());
        uc.execute("огонь").unwrap();
        assert_eq!(keyboard.taps(), ["f"]);
        uc.pause_for_profile();
        uc.voice_input_enabled.store(false, Ordering::SeqCst);
        uc.finish_profile_load(true);
        uc.execute("огонь").unwrap();
        assert_eq!(keyboard.taps(), ["f"]);
    }

    #[test]
    fn traced_execution_records_analysis_and_keyboard_with_utterance_id() {
        let command = RecognizedCommand::new("fire", 1.0, "огонь").unwrap();
        let diagnostics = Arc::new(VecDiagnostics::default());
        let uc = make_uc(
            make_keyboard(),
            make_analyzer(vec![command]),
            test_schemas(),
        )
        .with_diagnostics(diagnostics.clone());

        uc.execute_traced("огонь", Some(42), Some(Instant::now()))
            .unwrap();

        let events = diagnostics.events.lock().unwrap();
        assert!(events.iter().any(|event| matches!(
            event,
            DiagnosticEvent::CommandAnalysis {
                utterance_id: Some(42),
                ..
            }
        )));
        assert!(events.iter().any(|event| matches!(
            event,
            DiagnosticEvent::KeyboardDispatch {
                utterance_id: Some(42),
                schema_id,
                ..
            } if schema_id == "fire"
        )));
    }

    fn make_uc_with_sink(
        keyboard: Arc<FakeKeyboardController>,
        analyzer: Arc<dyn CommandAnalyzer>,
        schemas: Vec<CommandSchema>,
        sink: Arc<VecSink>,
    ) -> ExecuteCommandUseCase {
        ExecuteCommandUseCase::new(
            keyboard,
            analyzer,
            sink,
            make_schemas(schemas),
            ExecuteCommandOptions::default(),
            Arc::new(AtomicBool::new(true)),
            Arc::new(NoopSystemCommandEffects),
        )
    }

    fn make_uc_voice_and_effects(
        keyboard: Arc<FakeKeyboardController>,
        analyzer: Arc<dyn CommandAnalyzer>,
        schemas: Vec<CommandSchema>,
        voice: Arc<AtomicBool>,
        effects: Arc<dyn SystemCommandEffects>,
    ) -> ExecuteCommandUseCase {
        ExecuteCommandUseCase::new(
            keyboard,
            analyzer,
            make_sink(),
            make_schemas(schemas),
            ExecuteCommandOptions::default(),
            voice,
            effects,
        )
    }

    fn make_uc_with_gate(
        keyboard: Arc<FakeKeyboardController>,
        analyzer: Arc<dyn CommandAnalyzer>,
        schemas: Vec<CommandSchema>,
        execution_gate: CommandExecutionGateConfig,
    ) -> ExecuteCommandUseCase {
        let analyzer = Arc::new(GatedCommandAnalyzer::new(analyzer, execution_gate));
        ExecuteCommandUseCase::new(
            keyboard,
            analyzer,
            make_sink(),
            make_schemas(schemas),
            ExecuteCommandOptions::new(0.5),
            Arc::new(AtomicBool::new(true)),
            Arc::new(NoopSystemCommandEffects),
        )
    }

    #[derive(Debug, Default)]
    struct RecordingSystemEffects {
        names: Mutex<Vec<String>>,
    }

    impl RecordingSystemEffects {
        fn names(&self) -> Vec<String> {
            self.names.lock().unwrap().clone()
        }
    }

    impl SystemCommandEffects for RecordingSystemEffects {
        fn dispatch(&self, action_name: &str) -> bool {
            self.names.lock().unwrap().push(action_name.to_string());
            true
        }
    }

    #[test]
    fn key_press_action_executed() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("огонь").unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].schema_id, "fire");
        assert!(results[0].success);
        assert_eq!(results[0].action, CommandAction::key_press("f"));
        assert_eq!(keyboard.taps(), vec!["f"]);
    }

    #[test]
    fn key_hold_action_executed() {
        let reload = RecognizedCommand::new("reload", 0.90, "перезарядка").unwrap();
        let analyzer = make_analyzer(vec![reload]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("перезарядка").unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert_eq!(
            results[0].action,
            CommandAction::KeyHold {
                key: "r".into(),
                duration_ms: 500,
            }
        );
        assert_eq!(keyboard.holds(), vec![("r".into(), 500)]);
    }

    #[test]
    fn combo_action_executed() {
        let combo = RecognizedCommand::new("combo", 0.90, "комбо").unwrap();
        let analyzer = make_analyzer(vec![combo]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("комбо").unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert_eq!(
            results[0].action,
            CommandAction::Combo {
                keys: vec!["ctrl".into(), "c".into()],
            }
        );
        assert_eq!(
            keyboard.combos(),
            vec![vec!["ctrl".to_string(), "c".to_string()]]
        );
    }

    #[test]
    fn system_action_dispatches_effects() {
        let toggle = RecognizedCommand::new("toggle", 0.90, "переключить").unwrap();
        let analyzer = make_analyzer(vec![toggle]);
        let keyboard = make_keyboard();
        let effects = Arc::new(RecordingSystemEffects::default());

        let uc = make_uc_voice_and_effects(
            keyboard.clone(),
            analyzer,
            test_schemas(),
            Arc::new(AtomicBool::new(true)),
            effects.clone(),
        );
        let results = uc.execute("переключить").unwrap();

        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert_eq!(
            results[0].action,
            CommandAction::SystemAction {
                name: "toggle_listening".into(),
            }
        );
        assert_eq!(effects.names(), vec!["toggle_listening".to_string()]);
        assert!(keyboard.taps().is_empty());
        assert!(keyboard.holds().is_empty());
        assert!(keyboard.combos().is_empty());
    }

    #[test]
    fn keyboard_skipped_when_voice_input_disabled() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = make_keyboard();
        let sink = make_sink();
        let uc = ExecuteCommandUseCase::new(
            keyboard.clone(),
            analyzer,
            sink.clone(),
            make_schemas(test_schemas()),
            ExecuteCommandOptions::default(),
            Arc::new(AtomicBool::new(false)),
            Arc::new(NoopSystemCommandEffects),
        );
        let results = uc.execute("огонь").unwrap();
        assert!(results.is_empty());
        assert!(keyboard.taps().is_empty());
        assert_eq!(
            sink.events(),
            vec![PipelineEvent::CommandBlocked {
                schema_id: "fire".into(),
                confidence: 0.95,
                source_text: "огонь".into(),
                word_span: None,
            }]
        );
    }

    #[test]
    fn system_action_runs_when_voice_input_disabled() {
        let toggle = RecognizedCommand::new("toggle", 0.90, "переключить").unwrap();
        let analyzer = make_analyzer(vec![toggle]);
        let keyboard = make_keyboard();
        let effects = Arc::new(RecordingSystemEffects::default());
        let uc = make_uc_voice_and_effects(
            keyboard.clone(),
            analyzer,
            test_schemas(),
            Arc::new(AtomicBool::new(false)),
            effects.clone(),
        );
        let results = uc.execute("переключить").unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[0].success);
        assert_eq!(effects.names(), vec!["toggle_listening".to_string()]);
    }

    #[test]
    fn compound_with_system_skips_keyboard_leaves() {
        let sys = RecognizedCommand::new_with_word_span("toggle", 0.95, "x", Some((0, 1))).unwrap();
        let key = RecognizedCommand::new_with_word_span("fire", 0.95, "y", Some((1, 2))).unwrap();
        let compound =
            CompoundRecognizedCommand::new("root", vec![sys, key], 0.95, vec![], (0, 2)).unwrap();
        let analyzer = Arc::new(DualFakeAnalyzer {
            compounds: vec![compound],
            flat: vec![],
        });
        let keyboard = make_keyboard();
        let effects = Arc::new(RecordingSystemEffects::default());
        let schemas = vec![
            CommandSchema::new(
                "toggle",
                vec!["a".into()],
                CommandAction::system_action("unmute_comms").unwrap(),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "fire",
                vec!["b".into()],
                CommandAction::key_press("f"),
                1,
                "",
            )
            .unwrap(),
        ];
        let uc = make_uc_voice_and_effects(
            keyboard.clone(),
            analyzer,
            schemas,
            Arc::new(AtomicBool::new(true)),
            effects.clone(),
        );
        let results = uc.execute("dummy").unwrap();
        assert_eq!(results.len(), 1);
        assert!(matches!(
            results[0].action,
            CommandAction::SystemAction { .. }
        ));
        assert!(keyboard.taps().is_empty());
        assert_eq!(effects.names(), vec!["unmute_comms"]);
    }

    #[test]
    fn empty_candidates_returns_empty() {
        let analyzer = make_analyzer(vec![]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("непонятный текст").unwrap();

        assert!(results.is_empty());
        assert!(keyboard.taps().is_empty());
    }

    #[test]
    fn long_utterance_low_coverage_rejects_compound() {
        let subject =
            RecognizedCommand::new_with_word_span("to_all_lance", 0.95, "отряду", Some((8, 9)))
                .unwrap();
        let attack =
            RecognizedCommand::new_with_word_span("attack", 0.95, "атакуем цель", Some((10, 12)))
                .unwrap();
        let compound =
            CompoundRecognizedCommand::new("order", vec![subject, attack], 0.95, vec![], (8, 12))
                .unwrap();
        let analyzer = Arc::new(DualFakeAnalyzer {
            compounds: vec![compound],
            flat: vec![],
        });
        let keyboard = make_keyboard();
        let schemas = vec![
            CommandSchema::new(
                "to_all_lance",
                vec!["отряд".into()],
                CommandAction::key_press("f1"),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "attack",
                vec!["атакуй".into()],
                CommandAction::key_press("f1"),
                1,
                "",
            )
            .unwrap(),
        ];

        let uc = make_uc_with_gate(
            keyboard.clone(),
            analyzer,
            schemas,
            CommandExecutionGateConfig::default(),
        );
        let results = uc
            .execute("так я вот смотрю ведь мы все тяговый отряду амок атакуем цель")
            .unwrap();

        assert!(results.is_empty());
        assert!(keyboard.taps().is_empty());
    }

    #[test]
    fn compact_compound_is_not_rejected_by_execution_gate() {
        let subject =
            RecognizedCommand::new_with_word_span("to_all_lance", 0.95, "отряд", Some((0, 1)))
                .unwrap();
        let attack =
            RecognizedCommand::new_with_word_span("attack", 0.95, "такой цель", Some((1, 3)))
                .unwrap();
        let compound =
            CompoundRecognizedCommand::new("order", vec![subject, attack], 0.95, vec![], (0, 3))
                .unwrap();
        let analyzer = Arc::new(DualFakeAnalyzer {
            compounds: vec![compound],
            flat: vec![],
        });
        let keyboard = make_keyboard();
        let schemas = vec![
            CommandSchema::new(
                "to_all_lance",
                vec!["отряд".into()],
                CommandAction::key_press("f1"),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "attack",
                vec!["атакуй".into()],
                CommandAction::key_press("f1"),
                1,
                "",
            )
            .unwrap(),
        ];

        let uc = make_uc_with_gate(
            keyboard.clone(),
            analyzer,
            schemas,
            CommandExecutionGateConfig::default(),
        );
        let results = uc.execute("отряд такой цель").unwrap();

        assert_eq!(results.len(), 2);
        assert_eq!(keyboard.taps(), vec!["f1", "f1"]);
    }

    #[test]
    fn execution_gate_uses_configured_thresholds() {
        let fire =
            RecognizedCommand::new_with_word_span("fire", 0.95, "огонь", Some((6, 7))).unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = make_keyboard();
        let gate = CommandExecutionGateConfig {
            enabled: true,
            long_utterance_min_words: 4,
            min_coverage_ratio: 0.1,
            max_extra_words: 10,
        };

        let uc = make_uc_with_gate(keyboard.clone(), analyzer, test_schemas(), gate);
        let results = uc
            .execute("это просто длинная фраза где случайно огонь")
            .unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(keyboard.taps(), vec!["f"]);
    }

    #[test]
    fn one_tap_failure_does_not_prevent_next_command() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let reload = RecognizedCommand::new("reload", 0.90, "перезарядка").unwrap();
        let analyzer = make_analyzer(vec![fire, reload]);

        let keyboard = Arc::new(FakeKeyboardController::with_failing_tap("f"));
        let sink = make_sink();

        let uc = make_uc_with_sink(keyboard.clone(), analyzer, test_schemas(), sink.clone());
        let results = uc.execute("огонь перезарядка").unwrap();

        assert_eq!(results.len(), 2);
        assert!(!results[0].success);
        assert!(results[1].success);

        let holds = keyboard.holds();
        assert_eq!(holds.len(), 1);
        assert_eq!(holds[0], ("r".into(), 500));

        let events = sink.events();
        let errors: Vec<_> = events
            .iter()
            .filter(|e| matches!(e, PipelineEvent::Error { .. }))
            .collect();
        assert_eq!(errors.len(), 1);
    }

    #[test]
    fn low_confidence_filtered_out() {
        let fire = RecognizedCommand::new("fire", 0.3, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("огонь").unwrap();

        assert!(results.is_empty());
        assert!(keyboard.taps().is_empty());
    }

    #[test]
    fn command_executed_event_published() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = make_keyboard();
        let sink = make_sink();

        let uc = make_uc_with_sink(keyboard.clone(), analyzer, test_schemas(), sink.clone());
        uc.execute("огонь").unwrap();

        let events = sink.events();
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0],
            PipelineEvent::CommandExecuted {
                schema_id: "fire".into(),
                action: format!("{:?}", CommandAction::key_press("f")),
            }
        );
    }

    #[test]
    fn error_event_published_on_keyboard_failure() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let analyzer = make_analyzer(vec![fire]);
        let keyboard = Arc::new(FakeKeyboardController::with_failing_tap("f"));
        let sink = make_sink();

        let uc = make_uc_with_sink(keyboard.clone(), analyzer, test_schemas(), sink.clone());
        let results = uc.execute("огонь").unwrap();

        assert_eq!(results.len(), 1);
        assert!(!results[0].success);

        let events = sink.events();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            PipelineEvent::Error { source, .. } if source == "keyboard"
        ));
    }

    #[test]
    fn unknown_schema_id_emits_error_and_skips() {
        let unknown = RecognizedCommand::new("nonexistent", 0.95, "тест").unwrap();
        let analyzer = make_analyzer(vec![unknown]);
        let keyboard = make_keyboard();
        let sink = make_sink();

        let uc = make_uc_with_sink(keyboard.clone(), analyzer, test_schemas(), sink.clone());
        let results = uc.execute("тест").unwrap();

        assert!(results.is_empty());
        let events = sink.events();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            PipelineEvent::Error { source, context } if source == "execute_command" && context.contains("nonexistent")
        ));
    }

    #[test]
    fn multiple_commands_all_executed() {
        let fire = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        let reload = RecognizedCommand::new("reload", 0.90, "перезарядка").unwrap();
        let analyzer = make_analyzer(vec![fire, reload]);
        let keyboard = make_keyboard();

        let uc = make_uc(keyboard.clone(), analyzer, test_schemas());
        let results = uc.execute("огонь перезарядка").unwrap();

        assert_eq!(results.len(), 2);
        assert!(results[0].success);
        assert!(results[1].success);
        assert_eq!(keyboard.taps(), vec!["f"]);
        assert_eq!(keyboard.holds(), vec![("r".into(), 500)]);
    }

    #[test]
    fn spans_overlap_detects_shared_token() {
        assert!(super::spans_overlap((0, 2), (1, 3)));
        assert!(!super::spans_overlap((0, 1), (1, 2)));
    }

    #[test]
    fn compound_leaves_executed_before_non_overlapping_flat() {
        let l1 = RecognizedCommand::new_with_word_span("leaf1", 0.95, "a", Some((0, 1))).unwrap();
        let l2 = RecognizedCommand::new_with_word_span("leaf2", 0.95, "b", Some((1, 2))).unwrap();
        let compound =
            CompoundRecognizedCommand::new("root", vec![l1, l2], 0.95, vec![], (0, 2)).unwrap();
        let cancel =
            RecognizedCommand::new_with_word_span("cancel", 0.95, "c", Some((2, 3))).unwrap();
        let analyzer = Arc::new(DualFakeAnalyzer {
            compounds: vec![compound],
            flat: vec![cancel],
        });
        let keyboard = make_keyboard();
        let schemas = vec![
            CommandSchema::new(
                "leaf1",
                vec!["x".into()],
                CommandAction::key_press("k1"),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "leaf2",
                vec!["y".into()],
                CommandAction::key_press("k2"),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "cancel",
                vec!["z".into()],
                CommandAction::key_press("k3"),
                1,
                "",
            )
            .unwrap(),
        ];
        let uc = make_uc(keyboard.clone(), analyzer, schemas);
        let results = uc.execute("dummy").unwrap();
        assert_eq!(results.len(), 3);
        assert_eq!(keyboard.taps(), vec!["k1", "k2", "k3"]);
    }

    #[test]
    fn flat_skipped_when_overlapping_compound_span() {
        let l1 = RecognizedCommand::new_with_word_span("leaf1", 0.95, "a", Some((0, 1))).unwrap();
        let compound =
            CompoundRecognizedCommand::new("root", vec![l1], 0.95, vec![], (0, 2)).unwrap();
        let overlap_flat =
            RecognizedCommand::new_with_word_span("other", 0.95, "b", Some((1, 2))).unwrap();
        let analyzer = Arc::new(DualFakeAnalyzer {
            compounds: vec![compound],
            flat: vec![overlap_flat],
        });
        let keyboard = make_keyboard();
        let schemas = vec![
            CommandSchema::new(
                "leaf1",
                vec!["x".into()],
                CommandAction::key_press("k1"),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "other",
                vec!["y".into()],
                CommandAction::key_press("k9"),
                1,
                "",
            )
            .unwrap(),
        ];
        let uc = make_uc(keyboard.clone(), analyzer, schemas);
        let results = uc.execute("dummy").unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(keyboard.taps(), vec!["k1"]);
    }

    #[test]
    fn overlapping_compounds_do_not_execute_twice() {
        let order_subject = RecognizedCommand::new_with_word_span(
            "to_second_lancemate",
            0.95,
            "браво",
            Some((0, 1)),
        )
        .unwrap();
        let order_directive =
            RecognizedCommand::new_with_word_span("follow_me", 0.95, "за мной", Some((1, 3)))
                .unwrap();
        let tank_subject =
            RecognizedCommand::new_with_word_span("tank_unit", 0.94, "танки", Some((0, 1)))
                .unwrap();
        let tank_directive =
            RecognizedCommand::new_with_word_span("tank_follow_me", 0.94, "за мной", Some((1, 3)))
                .unwrap();

        let compound_order = CompoundRecognizedCommand::new(
            "order",
            vec![order_subject, order_directive],
            0.95,
            vec![],
            (0, 3),
        )
        .unwrap();
        let compound_tank = CompoundRecognizedCommand::new(
            "tank_order",
            vec![tank_subject, tank_directive],
            0.94,
            vec![],
            (0, 3),
        )
        .unwrap();

        let analyzer = Arc::new(DualFakeAnalyzer {
            compounds: vec![compound_order, compound_tank],
            flat: vec![],
        });
        let keyboard = make_keyboard();
        let schemas = vec![
            CommandSchema::new(
                "to_second_lancemate",
                vec!["браво".into()],
                CommandAction::key_press("f3"),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "follow_me",
                vec!["за мной".into()],
                CommandAction::key_press("f2"),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "tank_unit",
                vec!["танки".into()],
                CommandAction::key_press("numpad0"),
                1,
                "",
            )
            .unwrap(),
            CommandSchema::new(
                "tank_follow_me",
                vec!["за мной".into()],
                CommandAction::key_press("numpad6"),
                1,
                "",
            )
            .unwrap(),
        ];
        let uc = make_uc(keyboard.clone(), analyzer, schemas);

        let results = uc.execute("браво за мной").unwrap();

        assert_eq!(results.len(), 2);
        assert_eq!(keyboard.taps(), vec!["f3", "f2"]);
    }
}
