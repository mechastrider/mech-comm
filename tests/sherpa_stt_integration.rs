//! Integration tests for Sherpa STT engine on fixed WAV fixtures.
//!
//! Run explicitly with Sherpa feature and local model:
//! `cargo test --test sherpa_stt_integration --features sherpa -- --ignored --nocapture`

#[cfg(feature = "sherpa")]
mod sherpa_tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use mech_comm_application::dto::{AppConfig, SttConfig, SttEngineKind};
    use mech_comm_application::ports::{ConfigRepository, PresetRepository, SttEngine};
    use mech_comm_domain::{AudioChunk, RecognitionResult};
    use mech_comm_infrastructure::command::{
        merge_nodes_with_system, whole_command_phrases, JsonPresetRepository,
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
            // - var/problem_cases/cases.txt (utt-1148, utt-1149)
            SttFixture {
                audio_rel_path: "good_01_attack.wav",
                expected_text: "а то яд за мной",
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
                expected_text: "а то я за мной",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_1.wav",
                expected_text: "копье а такое",
            },
            SttFixture {
                audio_rel_path: "diag_s1778087055652_utt_2.wav",
                expected_text: "ленс атакой",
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
        ]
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

    fn hotwords_mode() -> String {
        std::env::var("MECH_COMM_HOTWORDS_MODE")
            .unwrap_or_else(|_| "words".to_string())
            .to_lowercase()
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

    fn load_hotwords_from_active_preset() -> Vec<String> {
        let app = load_app_config();
        let preset_id = app
            .active_preset_id
            .unwrap_or_else(|| "mw5mercs.default".to_string());
        let repo = JsonPresetRepository::with_default_dir();
        let nodes = repo
            .load_preset_nodes(&preset_id)
            .unwrap_or_else(|e| panic!("failed to load preset nodes {preset_id}: {e}"));
        let merged = merge_nodes_with_system(nodes);
        let phrases = whole_command_phrases(&merged);
        match hotwords_mode().as_str() {
            "phrases" => phrases,
            "words" => build_hotwords_words(&phrases),
            other => {
                panic!("unsupported MECH_COMM_HOTWORDS_MODE={other}; use 'words' or 'phrases'")
            }
        }
    }

    fn recognize_once(engine: &mut SherpaSttEngine, samples: Vec<i16>, sample_rate: u32) -> String {
        let out: Arc<Mutex<Vec<RecognitionResult>>> = Arc::new(Mutex::new(Vec::new()));
        let out_cb = out.clone();
        engine
            .start_streaming(Box::new(move |result| {
                out_cb.lock().unwrap().push(result);
            }))
            .expect("start streaming");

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
        let started = std::time::Instant::now();
        loop {
            let has_final = {
                let results = out.lock().unwrap();
                results
                    .iter()
                    .any(|r| r.is_final && !r.text.trim().is_empty())
            };
            if has_final || started.elapsed() > std::time::Duration::from_secs(5) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }

        engine.stop_streaming().expect("stop streaming");

        let results = out.lock().unwrap();
        results
            .iter()
            .rev()
            .find(|r| r.is_final)
            .map(|r| r.text.trim().to_string())
            .or_else(|| results.last().map(|r| r.text.trim().to_string()))
            .unwrap_or_default()
    }

    #[test]
    #[ignore = "requires local sherpa model configured in config.yaml (or MECH_COMM_CONFIG)"]
    fn sherpa_recognizes_fixed_audio_fixtures() {
        let mut engine = SherpaSttEngine::new(&make_sherpa_config()).expect("create Sherpa engine");
        let hotwords = load_hotwords_from_active_preset();
        engine
            .set_command_grammar_phrases(hotwords)
            .expect("set hotwords from active preset");
        let base = fixtures_dir();
        let mut mismatches = Vec::new();
        for case in test_fixtures() {
            let wav_path = base.join(case.audio_rel_path);
            let (samples, sr) = read_wav_pcm(&wav_path).expect("read WAV fixture");
            let actual = recognize_once(&mut engine, samples, sr);
            if actual != case.expected_text {
                mismatches.push(format!(
                    "{} => expected: {:?}, actual: {:?}",
                    wav_path.display(),
                    case.expected_text,
                    actual
                ));
            }
        }
        if !mismatches.is_empty() {
            panic!(
                "Sherpa STT mismatches ({}):\n{}",
                mismatches.len(),
                mismatches.join("\n")
            );
        }
    }
}
