//! Integration tests for Sherpa STT engine on fixed WAV fixtures.
//!
//! Run explicitly with Sherpa feature and local model:
//! `cargo test --test sherpa_stt_integration --features sherpa -- --ignored --nocapture`

#[cfg(feature = "sherpa")]
mod sherpa_tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    use mech_comm_application::dto::{
        AppConfig, Language, SherpaHotwordsMode, SttConfig, SttEngineKind,
    };
    use mech_comm_application::ports::{ConfigRepository, ProfileRepository, SttEngine};
    use mech_comm_domain::{AudioChunk, RecognitionResult};
    use mech_comm_infrastructure::command::{
        merge_nodes_with_system, whole_command_phrases, JsonProfileRepository,
    };
    use mech_comm_infrastructure::config::YamlConfigRepository;
    use mech_comm_infrastructure::stt::SherpaSttEngine;

    #[derive(Debug, Clone)]
    struct SttFixture {
        audio_rel_path: &'static str,
        expected_text: &'static str,
    }

    fn fixtures_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/stt_sherpa")
    }

    fn test_fixtures() -> Vec<SttFixture> {
        vec![
            // Expected texts are fixed from current engine behavior captured in diagnostics logs:
            // - var/diag/session-1777793569631-43284/events.jsonl (utt-1, utt-2, utt-4)
            // - var/diag/session-1778087055652-5080/events.jsonl (utt-1..utt-13)
            // - var/diag/session-1778860401999-15076/events.jsonl (selected problematic utterances)
            // - var/problem_cases/cases.txt (utt-1148, utt-1149)
            SttFixture {
                audio_rel_path: "good_01_attack.wav",
                expected_text: "а то ряд за мной",
            },
            SttFixture {
                audio_rel_path: "good_02_follow.wav",
                expected_text: "альфа занять позицию",
            },
            SttFixture {
                audio_rel_path: "good_03_system_toggle.wav",
                expected_text: "браво за мной",
            },
            SttFixture {
                audio_rel_path: "good_04_extra_utt3.wav",
                expected_text: "чайль открой огонь",
            },
            SttFixture {
                audio_rel_path: "good_05_extra_utt5.wav",
                expected_text: "переключить ночновидение",
            },
            SttFixture {
                audio_rel_path: "good_06_extra_utt6.wav",
                expected_text: "переключить тепловизор",
            },
            SttFixture {
                audio_rel_path: "problem_01_false_positive.wav",
                expected_text: "а ты это такой",
            },
            SttFixture {
                audio_rel_path: "problem_02_noise_phrase.wav",
                expected_text: "и от атакуй",
            },
            SttFixture {
                audio_rel_path: "problem_03_extra_utt4.wav",
                expected_text: "а даёт за мной",
            },
            SttFixture {
                audio_rel_path: "problem_04_extra_utt5.wav",
                expected_text: "а то я надо за мной",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_1.wav",
                expected_text: "копье а такое",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_2.wav",
                expected_text: "лэнс атакой",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_3.wav",
                expected_text: "все за мной",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_4.wav",
                expected_text: "все в атаку",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_5.wav",
                expected_text: "альфа за мной",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_6.wav",
                expected_text: "браво атакуй",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_7.wav",
                expected_text: "чайли занять позицию",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_8.wav",
                expected_text: "альфа такой цель",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_9.wav",
                expected_text: "браво займись им",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_10.wav",
                expected_text: "чали ко мне",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_11.wav",
                expected_text: "брав иди на точку",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_12.wav",
                expected_text: "чали на позицию",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_13.wav",
                expected_text: "всем прекратить огонь",
            },
            SttFixture {
                audio_rel_path: "diag_s1778860401999_utt_291_alf_pozavisim.wav",
                expected_text: "альфа займись им",
            },
            SttFixture {
                audio_rel_path: "diag_s1778860401999_utt_427_chto_u_menya_takoy.wav",
                expected_text: "что у меня такой",
            },
            SttFixture {
                audio_rel_path: "diag_s1778860401999_utt_428_chelovek_ya_takoy.wav",
                expected_text: "человек я такой",
            },
            SttFixture {
                audio_rel_path: "diag_s1778860401999_utt_444_a_togda_ty_takoy.wav",
                expected_text: "а тогда ты такой",
            },
            SttFixture {
                audio_rel_path: "diag_s1778860401999_utt_445_a_ty_ot_takoy.wav",
                expected_text: "а ты от такой",
            },
            SttFixture {
                audio_rel_path: "diag_s1778860401999_utt_448_otvet_atakuy.wav",
                expected_text: "ответ атакуй",
            },
            SttFixture {
                audio_rel_path: "diag_s1778860401999_utt_635_kto_to_takoy.wav",
                expected_text: "кто-то такой",
            },
            SttFixture {
                audio_rel_path: "diag_s1778860401999_utt_637_otvet_on_takoy.wav",
                expected_text: "ответ он такой",
            },
        ]
    }

    fn selected_fixtures() -> Vec<SttFixture> {
        let mut fixtures = test_fixtures();
        if let Ok(raw_filter) = std::env::var("MECH_COMM_SHERPA_FIXTURE_FILTER") {
            let filter = raw_filter.trim().to_lowercase();
            if !filter.is_empty() {
                fixtures.retain(|f| {
                    f.audio_rel_path.to_lowercase().contains(&filter)
                        || f.expected_text.to_lowercase().contains(&filter)
                });
            }
        }
        if let Ok(raw_limit) = std::env::var("MECH_COMM_SHERPA_FIXTURE_LIMIT") {
            if let Ok(limit) = raw_limit.trim().parse::<usize>() {
                fixtures.truncate(limit);
            }
        }
        fixtures
    }

    fn per_fixture_timeout() -> Duration {
        std::env::var("MECH_COMM_SHERPA_FIXTURE_TIMEOUT_MS")
            .ok()
            .and_then(|v| v.trim().parse::<u64>().ok())
            .map(Duration::from_millis)
            .unwrap_or_else(|| Duration::from_millis(2000))
    }

    fn read_wav_pcm(path: &Path) -> std::io::Result<(Vec<i16>, u32)> {
        let data = std::fs::read(path)?;
        if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "not a valid WAV file",
            ));
        }

        let mut sample_rate = 16000u32;
        let mut channels = 1u16;
        let mut bits_per_sample = 16u16;
        let mut audio_data: &[u8] = &[];

        let mut pos = 12usize;
        while pos + 8 <= data.len() {
            let chunk_id = &data[pos..pos + 4];
            let chunk_size =
                u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
            let chunk_data_start = pos + 8;
            let chunk_data_end = chunk_data_start + chunk_size;

            if chunk_id == b"fmt " && chunk_size >= 16 {
                let fmt_data = &data[chunk_data_start..chunk_data_end.min(data.len())];
                channels = u16::from_le_bytes([fmt_data[2], fmt_data[3]]);
                sample_rate =
                    u32::from_le_bytes([fmt_data[4], fmt_data[5], fmt_data[6], fmt_data[7]]);
                bits_per_sample = u16::from_le_bytes([fmt_data[14], fmt_data[15]]);
            } else if chunk_id == b"data" {
                audio_data = &data[chunk_data_start..chunk_data_end.min(data.len())];
            }

            pos = chunk_data_start + chunk_size;
            if !pos.is_multiple_of(2) {
                pos += 1;
            }
        }

        if bits_per_sample != 16 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("expected 16-bit WAV, got {bits_per_sample}-bit"),
            ));
        }

        let raw_samples: Vec<i16> = audio_data
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();

        let mono_samples = if channels > 1 {
            raw_samples
                .chunks_exact(channels as usize)
                .map(|ch| ch[0])
                .collect()
        } else {
            raw_samples
        };

        Ok((mono_samples, sample_rate))
    }

    fn load_app_config() -> AppConfig {
        let config_path = std::env::var("MECH_COMM_CONFIG")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("config.yaml"));
        let repo = YamlConfigRepository::new(Some(config_path.clone()));
        repo.load()
            .unwrap_or_else(|e| panic!("failed to load config {}: {e}", config_path.display()))
    }

    fn make_sherpa_config() -> SttConfig {
        let app = load_app_config();
        assert_eq!(
            app.stt.engine,
            SttEngineKind::Sherpa,
            "config must use stt.engine: sherpa"
        );
        assert!(
            !app.stt.sherpa.model_dir.trim().is_empty(),
            "config must provide stt.sherpa.model_dir"
        );
        app.stt
    }

    fn normalize_token(token: &str) -> String {
        token
            .to_lowercase()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn hotwords_mode(app: &AppConfig) -> SherpaHotwordsMode {
        match std::env::var("MECH_COMM_HOTWORDS_MODE")
            .unwrap_or_default()
            .trim()
            .to_lowercase()
            .as_str()
        {
            "phrases" => SherpaHotwordsMode::Phrases,
            "words" => SherpaHotwordsMode::Words,
            _ => app.stt.sherpa.hotwords_mode,
        }
    }

    fn build_hotwords_words(phrases: &[String]) -> Vec<String> {
        let mut seen = std::collections::BTreeSet::new();
        for phrase in phrases {
            for token in phrase.split_whitespace() {
                let norm = normalize_token(token);
                if !norm.is_empty() {
                    seen.insert(norm);
                }
            }
        }
        seen.into_iter().collect()
    }

    fn load_hotwords_from_active_profile() -> Vec<String> {
        let app = load_app_config();
        let profile_id = app
            .active_profile_id
            .as_deref()
            .unwrap_or("mw5mercs.default");
        let repo = JsonProfileRepository::with_default_dir();
        let nodes = repo
            .load_profile_nodes(&profile_id)
            .unwrap_or_else(|e| panic!("failed to load profile nodes {profile_id}: {e}"));
        let merged = merge_nodes_with_system(nodes, Language::Ru);
        let phrases = whole_command_phrases(&merged);
        match hotwords_mode(&app) {
            SherpaHotwordsMode::Phrases => phrases,
            SherpaHotwordsMode::Words => build_hotwords_words(&phrases),
        }
    }

    fn recognize_once_in_active_stream(
        engine: &mut SherpaSttEngine,
        out: &Arc<Mutex<Vec<RecognitionResult>>>,
        samples: Vec<i16>,
        sample_rate: u32,
        timeout: Duration,
    ) -> String {
        let seen = out.lock().unwrap().len();

        engine
            .process_audio(AudioChunk {
                samples,
                sample_rate,
                channels: 1,
                timestamp_ms: 0,
            })
            .expect("process audio");
        engine.finalize_utterance().expect("finalize");

        // Offline Sherpa mode emits result from a background worker thread.
        let started = Instant::now();
        loop {
            let maybe_text = {
                let results = out.lock().unwrap();
                let fresh = &results[seen..];
                fresh
                    .iter()
                    .rev()
                    .find(|r| r.is_final && !r.text.trim().is_empty())
                    .map(|r| r.text.trim().to_string())
                    .or_else(|| fresh.last().map(|r| r.text.trim().to_string()))
            };
            if let Some(text) = maybe_text {
                return text;
            }
            if started.elapsed() > timeout {
                return String::new();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    #[ignore = "requires local sherpa model configured in config.yaml (or MECH_COMM_CONFIG)"]
    fn sherpa_recognizes_fixed_audio_fixtures() {
        let mut engine = SherpaSttEngine::new(&make_sherpa_config()).expect("create Sherpa engine");
        let hotwords = load_hotwords_from_active_profile();
        engine
            .set_command_grammar_phrases(hotwords)
            .expect("set hotwords from active profile");
        let base = fixtures_dir();
        let fixtures = selected_fixtures();
        assert!(
            !fixtures.is_empty(),
            "no fixtures selected; check MECH_COMM_SHERPA_FIXTURE_FILTER/MECH_COMM_SHERPA_FIXTURE_LIMIT"
        );
        let timeout = per_fixture_timeout();
        eprintln!(
            "sherpa fixture run: count={}, timeout_ms={}",
            fixtures.len(),
            timeout.as_millis()
        );

        let out: Arc<Mutex<Vec<RecognitionResult>>> = Arc::new(Mutex::new(Vec::new()));
        let out_cb = out.clone();
        engine
            .start_streaming(Box::new(move |result| {
                out_cb.lock().unwrap().push(result);
            }))
            .expect("start streaming");

        let mut mismatches = Vec::new();
        for case in fixtures {
            let wav_path = base.join(case.audio_rel_path);
            let (samples, sr) = read_wav_pcm(&wav_path).expect("read WAV fixture");
            let actual = recognize_once_in_active_stream(&mut engine, &out, samples, sr, timeout);
            if actual != case.expected_text {
                mismatches.push(format!(
                    "{} => expected: {:?}, actual: {:?}",
                    wav_path.display(),
                    case.expected_text,
                    actual
                ));
            }
        }
        engine.stop_streaming().expect("stop streaming");
        if !mismatches.is_empty() {
            panic!(
                "Sherpa STT mismatches ({}):\n{}",
                mismatches.len(),
                mismatches.join("\n")
            );
        }
    }
}
