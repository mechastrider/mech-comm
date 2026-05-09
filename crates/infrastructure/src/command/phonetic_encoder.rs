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
    for (i, ch1) in long.iter().enumerate() {
        let mut curr = Vec::with_capacity(short.len() + 1);
        curr.push(i + 1);
        for ch2 in short.iter() {
            let cost = if ch1 == ch2 { 0 } else { 1 };
            let val = (prev[curr.len()] + 1)
                .min(curr[curr.len() - 1] + 1)
                .min(prev[curr.len() - 1] + cost);
            curr.push(val);
        }
        prev = curr;
    }
    let dist = *prev.last().unwrap();
    1.0 - dist as f32 / max_len as f32
}

#[cfg(test)]
mod tests {
    use super::*;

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
