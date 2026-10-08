pub trait PhoneticEncoder: Send + Sync {
    fn encode(&self, text: &str) -> String;
}

#[derive(Debug, Clone)]
pub struct RussianPhoneticEncoder;

impl RussianPhoneticEncoder {
    fn char_to_phoneme(c: char) -> Option<&'static str> {
        match c {
            'а' | 'о' | 'я' => Some("a"),
            'у' | 'ю' => Some("u"),
            'ы' | 'и' => Some("i"),
            'е' | 'э' => Some("e"),
            'ё' => Some("o"),
            'б' => Some("b"),
            'п' => Some("p"),
            'в' => Some("v"),
            'ф' => Some("f"),
            'г' => Some("g"),
            'к' => Some("k"),
            'д' => Some("d"),
            'т' => Some("t"),
            'ж' => Some("zh"),
            'ш' => Some("sh"),
            'з' => Some("z"),
            'с' => Some("s"),
            'л' => Some("l"),
            'м' => Some("m"),
            'н' => Some("n"),
            'р' => Some("r"),
            'й' => Some("j"),
            'ц' => Some("ts"),
            'ч' => Some("ch"),
            'щ' => Some("sch"),
            'х' => Some("h"),
            'ь' | 'ъ' => Some(""),
            _ => None,
        }
    }
}

impl PhoneticEncoder for RussianPhoneticEncoder {
    fn encode(&self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        for c in text.chars().filter(|c| !c.is_whitespace()) {
            if let Some(s) = Self::char_to_phoneme(c) {
                result.push_str(s);
            } else {
                result.push(c);
            }
        }
        result
    }
}

/// Simplified English grapheme-to-phoneme normalization tuned for matching
/// STT output against known phrases (not for TTS). Digraphs are collapsed
/// first, then a per-char map, then consecutive duplicates are merged.
#[derive(Debug, Clone)]
pub struct EnglishPhoneticEncoder;

impl EnglishPhoneticEncoder {
    fn char_to_phoneme(c: char, next: Option<char>) -> Option<&'static str> {
        match c {
            // 'c' is soft before e/i/y, hard otherwise
            'c' => Some(match next {
                Some('e') | Some('i') | Some('y') => "s",
                _ => "k",
            }),
            'q' => Some("k"),
            'x' => Some("ks"),
            'z' => Some("s"),
            'a' | 'b' | 'd' | 'e' | 'f' | 'g' | 'h' | 'i' | 'j' | 'k' | 'l' | 'm' | 'n' | 'o'
            | 'p' | 'r' | 's' | 't' | 'u' | 'v' | 'w' | 'y' => None,
            _ => Some(""),
        }
    }

    fn apply_digraphs(word: &str) -> String {
        let mut out = String::with_capacity(word.len());
        let chars: Vec<char> = word.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            let pair = (chars[i], chars.get(i + 1).copied());
            let word_initial = i == 0;
            match pair {
                ('p', Some('h')) => {
                    out.push('f');
                    i += 2;
                }
                ('c', Some('k')) => {
                    out.push('k');
                    i += 2;
                }
                ('c', Some('h')) => {
                    out.push_str("sh");
                    i += 2;
                }
                ('w', Some('h')) => {
                    out.push('w');
                    i += 2;
                }
                ('k', Some('n')) if word_initial => {
                    out.push('n');
                    i += 2;
                }
                ('w', Some('r')) if word_initial => {
                    out.push('r');
                    i += 2;
                }
                ('g', Some('h')) if !word_initial => {
                    // silent as in "night", "fight"
                    i += 2;
                }
                ('s', Some('h')) => {
                    out.push_str("sh");
                    i += 2;
                }
                ('t', Some('h')) => {
                    out.push('t');
                    i += 2;
                }
                _ => {
                    out.push(chars[i]);
                    i += 1;
                }
            }
        }
        out
    }

    fn encode_word(word: &str) -> String {
        let reduced = Self::apply_digraphs(word);
        let chars: Vec<char> = reduced.chars().collect();
        let mut out = String::with_capacity(chars.len());
        for (i, &c) in chars.iter().enumerate() {
            let next = chars.get(i + 1).copied();
            match Self::char_to_phoneme(c, next) {
                Some(mapped) => out.push_str(mapped),
                None => out.push(c),
            }
        }
        // collapse consecutive duplicates ("attack" -> "atak")
        let mut collapsed = String::with_capacity(out.len());
        let mut prev = None;
        for c in out.chars() {
            if Some(c) != prev {
                collapsed.push(c);
            }
            prev = Some(c);
        }
        collapsed
    }
}

impl PhoneticEncoder for EnglishPhoneticEncoder {
    fn encode(&self, text: &str) -> String {
        let mut result = String::with_capacity(text.len());
        for word in text.to_lowercase().split_whitespace() {
            result.push_str(&Self::encode_word(word));
        }
        result
    }
}

pub fn levenshtein_similarity(s1: &str, s2: &str) -> f32 {
    if s1 == s2 {
        return 1.0;
    }
    let c1: Vec<char> = s1.chars().collect();
    let c2: Vec<char> = s2.chars().collect();
    let len1 = c1.len();
    let len2 = c2.len();
    let max_len = len1.max(len2);
    if max_len == 0 {
        return 1.0;
    }
    let (long, short) = if len1 >= len2 { (&c1, &c2) } else { (&c2, &c1) };
    let mut prev: Vec<usize> = (0..=short.len()).collect();
    let mut curr = vec![0; short.len() + 1];
    for (i, ch1) in long.iter().enumerate() {
        curr[0] = i + 1;
        for (j, ch2) in short.iter().enumerate() {
            let cost = if ch1 == ch2 { 0 } else { 1 };
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    let dist = *prev.last().unwrap();
    1.0 - dist as f32 / max_len as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference_similarity(left: &str, right: &str) -> f32 {
        let left: Vec<char> = left.chars().collect();
        let right: Vec<char> = right.chars().collect();
        let max_len = left.len().max(right.len());
        if max_len == 0 {
            return 1.0;
        }
        let mut distances = vec![vec![0; right.len() + 1]; left.len() + 1];
        for (i, row) in distances.iter_mut().enumerate() {
            row[0] = i;
        }
        for (j, value) in distances[0].iter_mut().enumerate() {
            *value = j;
        }
        for (i, a) in left.iter().enumerate() {
            for (j, b) in right.iter().enumerate() {
                distances[i + 1][j + 1] = (distances[i][j + 1] + 1)
                    .min(distances[i + 1][j] + 1)
                    .min(distances[i][j] + usize::from(a != b));
            }
        }
        1.0 - distances[left.len()][right.len()] as f32 / max_len as f32
    }

    proptest::proptest! {
        #[test]
        fn reused_rows_preserve_unicode_distance(
            left in proptest::collection::vec(proptest::prelude::any::<char>(), 0..24),
            right in proptest::collection::vec(proptest::prelude::any::<char>(), 0..24),
        ) {
            let left: String = left.into_iter().collect();
            let right: String = right.into_iter().collect();
            proptest::prop_assert_eq!(levenshtein_similarity(&left, &right).to_bits(), reference_similarity(&left, &right).to_bits());
        }
    }

    #[test]
    fn russian_encode_vowels() {
        let enc = RussianPhoneticEncoder;
        assert_eq!(enc.encode("ао"), "aa");
        assert_eq!(enc.encode("уи"), "ui");
        assert_eq!(enc.encode("еэ"), "ee");
    }

    #[test]
    fn russian_encode_consonants() {
        let enc = RussianPhoneticEncoder;
        assert_eq!(enc.encode("бп"), "bp");
        assert_eq!(enc.encode("жш"), "zhsh");
        assert_eq!(enc.encode("цчщ"), "tschsch");
    }

    #[test]
    fn russian_encode_soft_hard_signs() {
        let enc = RussianPhoneticEncoder;
        assert_eq!(enc.encode("оль"), "al");
        assert_eq!(enc.encode("ъъ"), "");
    }

    #[test]
    fn russian_encode_word() {
        let enc = RussianPhoneticEncoder;
        assert_eq!(enc.encode("огонь"), "agan");
        assert_eq!(enc.encode("атакуй"), "atakuj");
        assert_eq!(enc.encode("перезарядка"), "perezaradka");
    }

    #[test]
    fn russian_encode_strips_spaces() {
        let enc = RussianPhoneticEncoder;
        assert_eq!(enc.encode("огонь открыть"), "aganatkrit");
    }

    #[test]
    fn russian_encode_unknown_chars_kept() {
        let enc = RussianPhoneticEncoder;
        assert_eq!(enc.encode("hello"), "hello");
        assert_eq!(enc.encode("123"), "123");
    }

    #[test]
    fn english_encode_words() {
        let enc = EnglishPhoneticEncoder;
        assert_eq!(enc.encode("attack"), "atak");
        assert_eq!(enc.encode("alpha"), "alfa");
        assert_eq!(enc.encode("bravo"), "bravo");
        assert_eq!(enc.encode("charlie"), "sharlie");
        assert_eq!(enc.encode("night"), "nit");
        assert_eq!(enc.encode("knight"), "nit");
        assert_eq!(enc.encode("wrench"), "rensh");
    }

    #[test]
    fn english_encode_soft_and_hard_c_g() {
        let enc = EnglishPhoneticEncoder;
        assert_eq!(enc.encode("cancel"), "kansel");
        assert_eq!(enc.encode("target"), "target");
        assert_eq!(enc.encode("engage"), "engage");
    }

    #[test]
    fn english_encode_strips_spaces_and_case() {
        let enc = EnglishPhoneticEncoder;
        assert_eq!(enc.encode("Open Fire"), enc.encode("open fire"));
        assert_eq!(enc.encode("open fire"), "openfire");
    }

    #[test]
    fn english_encode_homophones_converge() {
        let enc = EnglishPhoneticEncoder;
        assert_eq!(enc.encode("phase"), enc.encode("fase"));
        assert_eq!(enc.encode("whether"), enc.encode("weter"));
    }

    #[test]
    fn levenshtein_identical() {
        assert_eq!(levenshtein_similarity("abc", "abc"), 1.0);
    }

    #[test]
    fn levenshtein_empty() {
        assert_eq!(levenshtein_similarity("", ""), 1.0);
        assert_eq!(levenshtein_similarity("a", ""), 0.0);
        assert_eq!(levenshtein_similarity("", "a"), 0.0);
    }

    #[test]
    fn levenshtein_single_edit() {
        let sim = levenshtein_similarity("abc", "abd");
        assert!((sim - (1.0 - 1.0 / 3.0)).abs() < f32::EPSILON);
    }

    #[test]
    fn levenshtein_russian() {
        let sim = levenshtein_similarity("огонь", "агонь");
        assert!((sim - (1.0 - 1.0 / 5.0)).abs() < f32::EPSILON);
    }

    #[test]
    fn levenshtein_symmetric() {
        let s1 = "kitten";
        let s2 = "sitting";
        assert_eq!(
            levenshtein_similarity(s1, s2),
            levenshtein_similarity(s2, s1)
        );
    }
}
