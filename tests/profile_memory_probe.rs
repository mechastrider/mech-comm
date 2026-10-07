use mech_comm_application::dto::{AppConfig, Language, LanguageHandle};
use mech_comm_application::ports::{CommandAnalyzer, ProfileRepository};
use mech_comm_infrastructure::command::{
    merge_nodes_with_system, JsonProfileRepository, PhoneticCommandAnalyzerV3,
};
use std::sync::{Arc, RwLock};
#[test]
#[ignore = "manual profile startup/RSS measurement; run in a separate process"]
fn measure_profile() {
    let dir = std::env::var("PROFILE_PROBE_DIR")
        .unwrap_or_else(|_| format!("{}/profiles", env!("CARGO_MANIFEST_DIR")));
    let id = std::env::var("PROFILE_PROBE_ID").unwrap_or_else(|_| "mw5clans.default".into());
    let lang = match std::env::var("PROFILE_PROBE_LANG")
        .as_deref()
        .unwrap_or("ru")
    {
        "ru" => Language::Ru,
        "en" => Language::En,
        other => panic!("unsupported PROFILE_PROBE_LANG: {other}"),
    };
    let handle = LanguageHandle::new(lang);
    let repo = JsonProfileRepository::with_language(dir, handle.clone());
    let nodes = merge_nodes_with_system(repo.load_profile_nodes(&id).unwrap(), lang);
    let config = AppConfig::default().command_analyzer;
    let start = std::time::Instant::now();
    let analyzer = PhoneticCommandAnalyzerV3::new(
        Arc::new(RwLock::new(nodes)),
        handle,
        config.max_ngram_length,
        config.min_confidence,
        config.v3.early_gate_max_words,
        config.v3.top_n,
        config.v3.short_word_max_len,
    );
    println!("PROFILE {} {:?} build={:?}", id, lang, start.elapsed());
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        for line in status
            .lines()
            .filter(|s| s.starts_with("VmRSS") || s.starts_with("VmHWM"))
        {
            println!("{line}");
        }
    }
    let words = if lang == Language::Ru {
        vec!["первый".to_owned(), "атакуй".to_owned()]
    } else {
        vec!["first".to_owned(), "attack".to_owned()]
    };
    let start = std::time::Instant::now();
    let result = analyzer.analyze_compound(&words);
    println!("analysis={:?} matches={}", start.elapsed(), result.len());
    assert!(!result.is_empty(), "probe command must match");
}
