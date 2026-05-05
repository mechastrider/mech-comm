//! Integration tests for Sherpa STT engine on fixed WAV fixtures.
//!
//! Run explicitly with Sherpa feature and local model:
//! `cargo test --test sherpa_stt_integration --features sherpa -- --ignored --nocapture`

#[cfg(feature = "sherpa")]
mod sherpa_tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use mech_comm_application::dto::{SherpaConfig, SherpaMode, SttConfig, SttEngineKind};
    use mech_comm_application::ports::SttEngine;
    use mech_comm_domain::{AudioChunk, RecognitionResult};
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

    fn make_sherpa_config() -> SttConfig {
        let model_dir = std::env::var("SHERPA_ONNX_MODEL_DIR")
            .expect("set SHERPA_ONNX_MODEL_DIR to a local Sherpa model directory");
        let mode = match std::env::var("SHERPA_ONNX_MODE").as_deref() {
            Ok("offline_transducer") => SherpaMode::OfflineTransducer,
            Ok("offline_sense_voice") => SherpaMode::OfflineSenseVoice,
            _ => SherpaMode::StreamingTransducer,
        };

        SttConfig {
            engine: SttEngineKind::Sherpa,
            sherpa: SherpaConfig {
                mode,
                model_dir,
                ..SherpaConfig::default()
            },
            ..SttConfig::default()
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
                results.iter().any(|r| r.is_final && !r.text.trim().is_empty())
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
    #[ignore = "requires SHERPA_ONNX_MODEL_DIR and local Sherpa model files"]
    fn sherpa_recognizes_fixed_audio_fixtures() {
        let mut engine = SherpaSttEngine::new(&make_sherpa_config()).expect("create Sherpa engine");
        let base = fixtures_dir();
        for case in test_fixtures() {
            let wav_path = base.join(case.audio_rel_path);
            let (samples, sr) = read_wav_pcm(&wav_path).expect("read WAV fixture");
            let actual = recognize_once(&mut engine, samples, sr);
            assert_eq!(actual, case.expected_text, "fixture {}", wav_path.display());
        }
    }
}
