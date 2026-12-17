use std::collections::BTreeMap;

use mech_comm_application::dialogue::{
    name_words, Character, CharacterNameMatcher, NameAccuracy, NameMatch,
};

use crate::command::{
    levenshtein_similarity, EnglishPhoneticEncoder, PhoneticEncoder, RussianPhoneticEncoder,
};

#[derive(Default)]
pub struct VoiceNameMatcher {
    by_length: BTreeMap<usize, Vec<Alias>>,
}

struct Alias {
    character: usize,
    words: Vec<Word>,
}

struct Word {
    text: String,
    key: Option<Key>,
    letters: usize,
}

enum Key {
    Russian(String),
    English(String),
}

fn russian_key(text: &str) -> String {
    // Devoice the final letter before encoding. Mapping encoded suffixes would also
    // change digraphs such as "zh". Game command keys deliberately stay unchanged.
    let mut folded = text.replace('ё', "е");
    let last = folded.pop().expect("nonempty name word");
    folded.push(match last {
        'д' => 'т',
        'б' => 'п',
        'г' => 'к',
        'з' => 'с',
        'в' => 'ф',
        'ж' => 'ш',
        other => other,
    });
    RussianPhoneticEncoder.encode(&folded)
}

impl Word {
    fn new(raw: &str) -> Self {
        let text = raw.to_lowercase();
        let letters = text.chars().count();
        let key = if text.chars().all(|c| matches!(c, 'а'..='я' | 'ё')) {
            let code = russian_key(&text);
            (!code.is_empty()).then_some(Key::Russian(code))
        } else if text.bytes().all(|c| c.is_ascii_lowercase()) {
            Some(Key::English(EnglishPhoneticEncoder.encode(&text)))
        } else {
            None
        };
        Self { text, key, letters }
    }

    fn similarity(&self, other: &Self, min_letters: usize) -> f32 {
        if self.text == other.text {
            return 1.0;
        }
        let (a, b) = match (&self.key, &other.key) {
            (Some(Key::Russian(a)), Some(Key::Russian(b)))
            | (Some(Key::English(a)), Some(Key::English(b))) => (a, b),
            _ => return 0.0,
        };
        if a == b {
            return 1.0;
        }
        if self.letters.min(other.letters) < min_letters {
            return 0.0;
        }
        // V3 flat phrase weights. Both sides are exactly one word.
        0.6 * levenshtein_similarity(a, b)
            + 0.3 * levenshtein_similarity(&self.text, &other.text)
            + 0.1
    }
}

impl CharacterNameMatcher for VoiceNameMatcher {
    fn prepare(&mut self, cast: &[Character]) {
        self.by_length.clear();
        for (character, person) in cast.iter().enumerate() {
            for alias in &person.voice_names {
                let words: Vec<_> = name_words(alias).map(Word::new).collect();
                if !words.is_empty() {
                    self.by_length
                        .entry(words.len())
                        .or_default()
                        .push(Alias { character, words });
                }
            }
        }
    }

    fn find(&self, input: &str, accuracy: NameAccuracy) -> Option<NameMatch> {
        let (&max_words, _) = self.by_length.last_key_value()?;
        let heard: Vec<_> = name_words(input).take(max_words).map(Word::new).collect();
        for (&words, aliases) in self.by_length.range(..=heard.len()).rev() {
            let prefix = &heard[..words];
            let mut exact = aliases.iter().filter(|alias| {
                alias
                    .words
                    .iter()
                    .zip(prefix)
                    .all(|(a, b)| a.text == b.text)
            });
            if let Some(first) = exact.next() {
                let unique = exact.all(|a| a.character == first.character);
                return Some(NameMatch {
                    character: unique.then_some(first.character),
                    words,
                    exact: true,
                });
            }

            let (min_letters, threshold, margin) = match accuracy {
                NameAccuracy::Strict => continue,
                NameAccuracy::Balanced => (5, 0.90, 0.10),
                NameAccuracy::Soft => (4, 0.80, 0.08),
            };
            // Include runners-up just below threshold when checking ambiguity.
            let mut scores = BTreeMap::<usize, f32>::new();
            for alias in aliases {
                let score = alias
                    .words
                    .iter()
                    .zip(prefix)
                    .map(|(a, b)| a.similarity(b, min_letters))
                    .fold(1.0, f32::min);
                let best = scores.entry(alias.character).or_default();
                *best = best.max(score);
            }
            let (&winner, &score) = scores.iter().max_by(|a, b| a.1.total_cmp(b.1))?;
            if score + f32::EPSILON < threshold {
                continue;
            }
            let unique = scores
                .iter()
                .all(|(&id, &other)| id == winner || score - other + f32::EPSILON >= margin);
            return Some(NameMatch {
                character: unique.then_some(winner),
                words,
                exact: false,
            });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use NameAccuracy::*;

    fn matcher(names: &[&[&str]]) -> VoiceNameMatcher {
        let mut matcher = VoiceNameMatcher::default();
        let cast: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, aliases)| Character {
                name: i.to_string(),
                id: i.to_string(),
                voice_names: aliases.iter().map(|s| s.to_string()).collect(),
                capabilities: vec!["dialogue".into()],
            })
            .collect();
        matcher.prepare(&cast);
        matcher
    }

    #[test]
    fn russian_final_pairs_are_local_to_name_matching() {
        for (name, heard) in [
            ("Фахад", "Фахат"),
            ("Боб", "Боп"),
            ("Олег", "Олек"),
            ("Дениз", "Денис"),
            ("Лев", "Леф"),
            ("Жорж", "Жорш"),
        ] {
            let m = matcher(&[&[name]]);
            assert_eq!(m.find(heard, Strict), None);
            assert_eq!(m.find(heard, Balanced).unwrap().character, Some(0));
            assert_ne!(
                RussianPhoneticEncoder.encode(&name.to_lowercase()),
                RussianPhoneticEncoder.encode(&heard.to_lowercase())
            );
        }
        let m = matcher(&[&["Фахад"]]);
        assert!(m.find("Фохад", Balanced).is_some());
        assert!(m.find("Фахар", Balanced).is_none());
        assert!(m.find("Фахар", Soft).is_some());
        assert!(m.find("где Фахад", Soft).is_none());
        assert!(m.find("Fahad", Soft).is_none());
    }

    #[test]
    fn longest_prefix_exact_ties_and_close_rivals() {
        let m = matcher(&[&["Денис", "Денис"], &["Дениз"], &["Денис Фахад"]]);
        assert_eq!(
            m.find("ДЕНИЗ, вопрос", Balanced).unwrap().character,
            Some(1)
        );
        assert_eq!(
            m.find("Денис Фахат, вопрос", Balanced).unwrap().character,
            Some(2)
        );
        let m = matcher(&[&["Фахад", "Фохад"], &["Фохат"]]);
        assert_eq!(m.find("Фахат", Balanced).unwrap().character, None);
        let m = matcher(&[&["Фахад", "Фохад"], &["Фахан"]]);
        assert_eq!(m.find("Фахар", Soft).unwrap().character, None);
        assert_eq!(m.find("Фахат", Balanced).unwrap().character, Some(0));
    }

    #[test]
    fn runner_up_below_threshold_can_still_block_delivery() {
        // One and two substitutions in ten letters, eleven encoded characters.
        // The lead is about 8.45 points, between the two required margins.
        let m = matcher(&[&["абвгдежзик"], &["абвгдежсик"]]);
        assert_eq!(m.find("абвгдежзит", Balanced).unwrap().character, None);
        assert_eq!(m.find("абвгдежзит", Soft).unwrap().character, Some(0));
    }

    #[test]
    fn english_short_names_and_catalogue_reset() {
        let mut m = matcher(&[&["Phil", "Bob", "Alexander"]]);
        assert!(m.find("Fil, test", Balanced).is_some());
        assert!(m.find("Rob, test", Soft).is_none());
        assert!(m.find("Alexandar test", Balanced).is_some());
        assert!(m.find("Alexandar test", Strict).is_none());
        m.prepare(&[]);
        assert!(m.find("Alexander", Balanced).is_none());
    }
}
