use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use mech_comm_application::dto::{AppConfig, Language, LanguageHandle, PipelineEvent};
use mech_comm_application::ports::{
    EventSink, GatedCommandAnalyzer, KeyboardController, NoopSystemCommandEffects,
    ProfileRepository,
};
use mech_comm_application::use_cases::{ExecuteCommandOptions, ExecuteCommandUseCase};
use mech_comm_domain::AppResult;
use mech_comm_infrastructure::command::{
    merge_nodes_with_system, JsonProfileRepository, PhoneticCommandAnalyzerV3,
};

#[derive(Default)]
struct RecordingKeyboard(Mutex<Vec<String>>);

impl KeyboardController for RecordingKeyboard {
    fn tap(&self, key: &str) -> AppResult<()> {
        self.0.lock().unwrap().push(key.to_owned());
        Ok(())
    }

    fn press(&self, _: &str) -> AppResult<()> {
        panic!("profiles must use taps")
    }
    fn release(&self, _: &str) -> AppResult<()> {
        panic!("profiles must use taps")
    }
    fn combo(&self, _: &[String]) -> AppResult<()> {
        panic!("profiles must use taps")
    }
    fn hold(&self, _: &str, _: u64) -> AppResult<()> {
        panic!("profiles must use taps")
    }
}

struct SilentSink;
impl EventSink for SilentSink {
    fn emit(&self, _: PipelineEvent) {}
}

fn pipeline(profile: &str, language: Language) -> (ExecuteCommandUseCase, Arc<RecordingKeyboard>) {
    pipeline_with_limit(
        profile,
        language,
        AppConfig::default().command_analyzer.max_ngram_length,
    )
}

fn pipeline_with_limit(
    profile: &str,
    language: Language,
    limit: usize,
) -> (ExecuteCommandUseCase, Arc<RecordingKeyboard>) {
    let handle = LanguageHandle::new(language);
    let repo = JsonProfileRepository::with_language(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("profiles"),
        handle.clone(),
    );
    let nodes = merge_nodes_with_system(repo.load_profile_nodes(profile).unwrap(), language);
    let config = AppConfig::default().command_analyzer;
    let raw = Arc::new(PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(nodes)),
        handle,
        limit,
        config.min_confidence,
        config.v3.early_gate_max_words,
        config.v3.top_n,
        config.v3.short_word_max_len,
    ));
    let keyboard = Arc::new(RecordingKeyboard::default());
    let executor = ExecuteCommandUseCase::new(
        keyboard.clone(),
        Arc::new(GatedCommandAnalyzer::new(raw, config.execution_gate)),
        Arc::new(SilentSink),
        Arc::new(RwLock::new(repo.load_profile(profile).unwrap())),
        ExecuteCommandOptions::new(config.min_confidence),
        Arc::new(AtomicBool::new(true)),
        Arc::new(NoopSystemCommandEffects),
    );
    (executor, keyboard)
}

fn assert_keys(
    executor: &ExecuteCommandUseCase,
    keyboard: &RecordingKeyboard,
    text: &str,
    expected: &[&str],
) {
    keyboard.0.lock().unwrap().clear();
    executor.execute(text).unwrap();
    assert_eq!(
        *keyboard.0.lock().unwrap(),
        expected,
        "recognized text: {text}"
    );
}

#[test]
fn modded_orders_preserve_address_and_directive() {
    for limit in [4, 8] {
        let (executor, keyboard) =
            pipeline_with_limit("mw5mercs_modded.default", Language::Ru, limit);
        for text in [
            "второй ленс вступай в бой",
            "второй лэнс действуй по усмотрению",
            "второй ланс найди и уничтожь",
            "второй ленс атакуй по готовности",
            "подкрепление атакуй по готовности",
            "танки атакуй по готовности",
        ] {
            assert_keys(&executor, &keyboard, text, &[]);
        }
        for (text, keys) in [
            ("второй ленс атакуй", &["numpad7"][..]),
            ("второй ленс на точку", &["numpad8"]),
            ("второй вступай в бой", &["f3", "f7"]),
            ("отряд атакуй по готовности", &["f1", "f7"]),
            ("альфа браво атакуй", &["f2", "f1", "f3", "f1"]),
        ] {
            assert_keys(&executor, &keyboard, text, keys);
        }
        for text in [
            "альфа браво атакуй по готовности",
            "альфа браво действуй по усмотрению",
        ] {
            assert_keys(
                &executor,
                &keyboard,
                text,
                if limit == 4 {
                    &[]
                } else {
                    &["f2", "f7", "f3", "f7"]
                },
            );
        }
        assert_keys(
            &executor,
            &keyboard,
            "браво чарли действовать по усмотрению",
            if limit == 4 {
                &[]
            } else {
                &["f3", "f7", "f4", "f7"]
            },
        );
    }
}

#[test]
fn modded_session_speech_does_not_issue_orders() {
    let (executor, keyboard) = pipeline("mw5mercs_modded.default", Language::Ru);
    for text in [
        "а у меня уже все места закончились",
        "а у меня есть четвертого уровня",
        "ну да видимо от меха еще зависит",
        "а у меня получилось",
        "кстати а у меня галстук то есть",
        "а у меня закончились боеприпасы для пушки",
        "равноценный обмен",
        "это это такой",
        "лэнс так давай мы тебя сразу начнем",
    ] {
        assert_keys(&executor, &keyboard, text, &[]);
    }
    for text in ["отмена", "отбой", "отмена приказа"] {
        assert_keys(&executor, &keyboard, text, &["f5"]);
    }
    assert_keys(&executor, &keyboard, "отзываю истребитель", &["numpad3"]);
}

#[test]
fn campaign_names_and_universal_addresses_execute_the_same_slot() {
    let cases = [
        (
            "mw5clans.default",
            Language::Ru,
            [
                "мия миа амелия саманта сэм",
                "эзра лэнс ланс",
                "лиам юичи юити сато",
                "наоми насир",
            ],
        ),
        (
            "mw5clans.default",
            Language::En,
            [
                "mia amelia samantha sam",
                "ezra lance",
                "liam yuichi sato",
                "naomi nasir",
            ],
        ),
        (
            "mw5clans_gb.default",
            Language::Ru,
            ["сэм сэмюэл сэмюэль", "тара", "рик беккер", "джон джонатан"],
        ),
        (
            "mw5clans_gb.default",
            Language::En,
            ["sam samuel", "tara", "rik rick bekker", "jon john jonathan"],
        ),
        (
            "mw5clans_wot.default",
            Language::Ru,
            [
                "руник",
                "валистер уолистер",
                "гроннигал грон гронни",
                "листан",
            ],
        ),
        (
            "mw5clans_wot.default",
            Language::En,
            [
                "runic runik",
                "valister walister",
                "gronnigal gron gronny",
                "listan",
            ],
        ),
    ];
    for (profile, language, slots) in cases {
        let (executor, keyboard) = pipeline(profile, language);
        let (attack, universal) = match language {
            Language::Ru => (
                "атакуй",
                [
                    "первый альфа",
                    "второй браво",
                    "третий чарли",
                    "четвертый дельта",
                ],
            ),
            Language::En => (
                "attack",
                [
                    "first alpha",
                    "second bravo",
                    "third charlie",
                    "fourth delta",
                ],
            ),
        };
        let first = slots[0].split_whitespace().next().unwrap();
        let second = slots[1].split_whitespace().next().unwrap();
        let conjunction = if language == Language::Ru {
            "и"
        } else {
            "and"
        };
        assert_keys(
            &executor,
            &keyboard,
            &format!("{first} {conjunction} {second} {attack}"),
            &["f2", "f1", "f3", "f1"],
        );
        let group = slots
            .iter()
            .map(|names| names.split_whitespace().next().unwrap())
            .collect::<Vec<_>>()
            .join(" ");
        assert_keys(
            &executor,
            &keyboard,
            &format!("{group} {attack}"),
            &["f2", "f1", "f3", "f1", "f4", "f1", "f5", "f1"],
        );
        let excluded = if language == Language::Ru {
            "александр"
        } else {
            "alexander"
        };
        assert_keys(&executor, &keyboard, &format!("{excluded} {attack}"), &[]);
        let foreign = match (profile, language) {
            ("mw5clans.default", Language::Ru) => "руник",
            ("mw5clans.default", Language::En) => "runik",
            (_, Language::Ru) => "юичи",
            (_, Language::En) => "yuichi",
        };
        assert_keys(&executor, &keyboard, &format!("{foreign} {attack}"), &[]);
        for (index, aliases) in slots.iter().enumerate() {
            let key = format!("f{}", index + 2);
            for alias in aliases
                .split_whitespace()
                .chain(universal[index].split_whitespace())
            {
                assert_keys(
                    &executor,
                    &keyboard,
                    &format!("{alias} {attack}"),
                    &[&key, "f1"],
                );
            }
        }
    }
}

#[test]
fn coyote_aircraft_aliases_select_distinct_support_keys() {
    for (language, aircraft) in [
        (
            Language::Ru,
            [
                vec!["истребитель", "перехватчик"],
                vec!["универсал", "мульти", "многоцелевой"],
                vec!["штурмовик", "страйкер", "бомбардировщик", "бомбер"],
            ],
        ),
        (
            Language::En,
            [
                vec!["fighter", "interceptor"],
                vec!["multi role", "multirole"],
                vec!["striker", "bomber"],
            ],
        ),
    ] {
        let (executor, keyboard) = pipeline("mw5mercs_modded.default", language);
        let verbs = match language {
            Language::Ru => vec!["вызвать", "вызываю", "запрашиваю"],
            Language::En => vec!["call", "request"],
        };
        for (aliases, key) in aircraft.iter().zip(["numpad3", "numpad2", "numpad1"]) {
            for alias in aliases {
                for verb in &verbs {
                    assert_keys(&executor, &keyboard, &format!("{verb} {alias}"), &[key]);
                }
                let recalls = match language {
                    Language::Ru => vec![
                        format!("отозвать {alias}"),
                        format!("{alias} на базу"),
                        format!("{alias} возвращайся на базу"),
                    ],
                    Language::En => vec![
                        format!("recall {alias}"),
                        format!("{alias} return to base"),
                        format!("{alias} return to the base"),
                    ],
                };
                for text in recalls {
                    assert_keys(&executor, &keyboard, &text, &["numpad3"]);
                }
            }
        }
        let recall_all = match language {
            Language::Ru => ["отозвать всю авиацию", "авиация на базу"],
            Language::En => ["recall all aircraft", "all aircraft return to base"],
        };
        for text in recall_all {
            assert_keys(&executor, &keyboard, text, &["numpad3"]);
        }
        let (attack, addresses) = match language {
            Language::Ru => ("атакуй", ["первый альфа", "второй браво", "третий чарли"]),
            Language::En => ("attack", ["first alpha", "second bravo", "third charlie"]),
        };
        for (slot, aliases) in addresses.iter().enumerate() {
            let key = format!("f{}", slot + 2);
            for alias in aliases.split_whitespace() {
                assert_keys(
                    &executor,
                    &keyboard,
                    &format!("{alias} {attack}"),
                    &[&key, "f1"],
                );
            }
        }
        assert_keys(&executor, &keyboard, "сегодня хорошая погода", &[]);
        assert_keys(&executor, &keyboard, "the weather is pleasant today", &[]);
    }
}

#[test]
fn modded_russian_reinforcement_calls_execute_once() {
    let (executor, keyboard) = pipeline("mw5mercs_modded.default", Language::Ru);
    for phrase in [
        "е мое вызываю подкрепление",
        "вызывай подкрепление",
        "вызывай второй отряд",
    ] {
        assert_keys(&executor, &keyboard, phrase, &["numpad9"]);
    }
    assert_keys(&executor, &keyboard, "вот и подкрепление", &[]);
}

#[test]
fn modded_lance_combat_orders_execute_selected_units_only() {
    let (executor, keyboard) = pipeline("mw5mercs_modded.default", Language::Ru);
    for (phrase, key) in [
        ("вступай в бой", "f7"),
        ("атакуй по готовности", "f7"),
        ("действуй по усмотрению", "f7"),
        ("огонь по усмотрению", "f7"),
        ("найди и уничтожь", "f8"),
        ("найди и уничтожить", "f8"),
        ("зачисти район", "f8"),
        ("зачистить район", "f8"),
    ] {
        for (address, selection) in [
            ("весь отряд", "f1"),
            ("первый", "f2"),
            ("второй", "f3"),
            ("третий", "f4"),
        ] {
            assert_keys(
                &executor,
                &keyboard,
                &format!("{address} {phrase}"),
                &[selection, key],
            );
        }
        assert_keys(&executor, &keyboard, phrase, &[]);
    }
    for text in ["танки вступай в бой", "подкрепление зачисти район"]
    {
        assert_keys(&executor, &keyboard, text, &[]);
    }
    assert_keys(
        &executor,
        &keyboard,
        "первый и второй найди и уничтожить",
        &["f2", "f8", "f3", "f8"],
    );
    assert_keys(&executor, &keyboard, "первый атакуй", &["f2", "f1"]);
    assert_keys(
        &executor,
        &keyboard,
        "браво чарли прочесывай",
        &["f3", "f8", "f4", "f8"],
    );
    assert_keys(
        &executor,
        &keyboard,
        "весь отряд уничтожить цель",
        &["f1", "f1"],
    );
}

#[test]
fn bundled_profile_languages_have_matching_actions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("crates/bootstrap/tauri.conf.json")).unwrap(),
    )
    .unwrap();
    let resources = manifest["bundle"]["resources"].as_object().unwrap();
    for profile in [
        "mw5clans.default",
        "mw5clans_gb.default",
        "mw5clans_wot.default",
        "mw5mercs_modded.default",
    ] {
        let actions = [Language::Ru, Language::En].map(|language| {
            let suffix = if language == Language::Ru { "ru" } else { "en" };
            let path = format!("profiles/{profile}.{suffix}.json");
            assert_eq!(resources[&format!("../../{path}")], path);
            let repo = JsonProfileRepository::with_language(
                root.join("profiles"),
                LanguageHandle::new(language),
            );
            repo.load_profile(profile)
                .unwrap()
                .into_iter()
                .map(|command| (command.id, command.action))
                .collect::<std::collections::BTreeMap<_, _>>()
        });
        assert_eq!(actions[0], actions[1], "profile {profile}");
    }
}

#[test]
fn prepared_profile_switch_keeps_gate_actions_and_stale_text_consistent() {
    use mech_comm_application::ports::{CommandAnalyzer, IdentityProfileComposition, SttEngine};
    use mech_comm_application::use_cases::{LoadProfileUseCase, ProfileBuffers};
    use mech_comm_domain::{AudioChunk, RecognitionResult};
    use std::time::Instant;
    struct SilentStt;
    impl SttEngine for SilentStt {
        fn start_streaming(
            &mut self,
            _: Box<dyn FnMut(RecognitionResult) + Send + 'static>,
        ) -> AppResult<()> {
            Ok(())
        }
        fn process_audio(&mut self, _: AudioChunk) -> AppResult<()> {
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
    }
    let temp = tempfile::tempdir().unwrap();
    for (name, key) in [("old", "f1"), ("new", "f2")] {
        let json = serde_json::json!({"commands": [{"name": "attack", "phrase_variations": ["attack"], "priority": 1, "action": {"type": "key_press", "key": key}}]});
        std::fs::write(
            temp.path().join(format!("{name}.default.en.json")),
            json.to_string(),
        )
        .unwrap();
    }
    let lang = LanguageHandle::new(Language::En);
    let nodes = Arc::new(RwLock::new(Vec::new()));
    let schemas = Arc::new(RwLock::new(Vec::new()));
    let loader = LoadProfileUseCase::new(
        Arc::new(JsonProfileRepository::with_language(
            temp.path(),
            lang.clone(),
        )),
        Arc::new(IdentityProfileComposition),
        ProfileBuffers {
            schemas: schemas.clone(),
            command_nodes: nodes.clone(),
        },
        Arc::new(Mutex::new(Box::new(SilentStt))),
    );
    let config = AppConfig::default().command_analyzer;
    let raw = Arc::new(PhoneticCommandAnalyzerV3::new(
        nodes,
        lang,
        config.max_ngram_length,
        config.min_confidence,
        config.v3.early_gate_max_words,
        config.v3.top_n,
        config.v3.short_word_max_len,
    ));
    let keyboard = Arc::new(RecordingKeyboard::default());
    let executor = ExecuteCommandUseCase::new(
        keyboard.clone(),
        Arc::new(GatedCommandAnalyzer::new(
            raw.clone(),
            config.execution_gate,
        )),
        Arc::new(SilentSink),
        schemas,
        ExecuteCommandOptions::new(config.min_confidence),
        Arc::new(AtomicBool::new(true)),
        Arc::new(NoopSystemCommandEffects),
    );
    for (name, key) in [("old", "f1"), ("new", "f2")] {
        let queued = Instant::now();
        executor.pause_for_profile();
        let prepared = loader.prepare(&format!("{name}.default")).unwrap();
        let index = executor
            .prepare_profile(&prepared.snapshot.command_nodes)
            .unwrap();
        assert_keys(&executor, &keyboard, "attack", &[]);
        if name == "new" {
            assert_eq!(
                loader.loaded_profile_snapshot().unwrap().name,
                "old.default"
            );
            assert_eq!(raw.analyze(&["attack".into()])[0].schema_id, "attack");
        }
        executor
            .commit_profile(|| {
                loader.commit(prepared)?;
                index.activate();
                Ok(())
            })
            .unwrap();
        executor.finish_profile_load(true);
        assert!(executor
            .execute_traced("attack", Some(1), Some(queued))
            .unwrap()
            .is_empty());
        assert_keys(&executor, &keyboard, "attack", &[key]);
    }
    executor.pause_for_profile();
    assert!(loader.prepare("missing.default").is_err());
    executor.finish_profile_load(true);
    assert_keys(&executor, &keyboard, "attack", &["f2"]);
}
