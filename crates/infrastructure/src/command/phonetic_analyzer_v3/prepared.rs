use std::collections::HashMap;

use super::PhoneticEncoder;

pub(super) struct PreparedPhrase {
    pub(super) text: String,
    pub(super) phonemes: String,
    pub(super) word_count: usize,
}

impl PreparedPhrase {
    pub(super) fn new(text: String, word_count: usize, encoder: &dyn PhoneticEncoder) -> Self {
        let phonemes = encoder.encode(&text);
        Self {
            text,
            phonemes,
            word_count,
        }
    }
}

pub(super) struct InputSegments<'a> {
    tokens: Vec<&'a str>,
    encoder: &'a dyn PhoneticEncoder,
    segments: HashMap<(usize, usize), PreparedPhrase>,
}

impl<'a> InputSegments<'a> {
    pub(super) fn new(text: &'a str, encoder: &'a dyn PhoneticEncoder) -> Self {
        Self {
            tokens: text.split_whitespace().collect(),
            encoder,
            segments: HashMap::new(),
        }
    }

    pub(super) fn len(&self) -> usize {
        self.tokens.len()
    }

    pub(super) fn get(&mut self, start: usize, end: usize) -> &PreparedPhrase {
        self.segments.entry((start, end)).or_insert_with(|| {
            PreparedPhrase::new(self.tokens[start..end].join(" "), end - start, self.encoder)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::phonetic_encoder::{EnglishPhoneticEncoder, RussianPhoneticEncoder};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingEncoder(AtomicUsize);

    impl PhoneticEncoder for CountingEncoder {
        fn encode(&self, text: &str) -> String {
            self.0.fetch_add(1, Ordering::Relaxed);
            text.into()
        }
    }

    #[test]
    fn repeated_span_is_encoded_once_and_caches_are_isolated() {
        let encoder = CountingEncoder(AtomicUsize::new(0));
        let mut first = InputSegments::new("alpha attack", &encoder);
        assert_eq!(first.get(0, 1).text, "alpha");
        assert_eq!(first.get(0, 1).phonemes, "alpha");
        assert_eq!(encoder.0.load(Ordering::Relaxed), 1);
        let mut second = InputSegments::new("bravo attack", &encoder);
        assert_eq!(second.get(0, 1).text, "bravo");
        assert_eq!(encoder.0.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn cached_spans_preserve_word_boundaries_in_both_languages() {
        for encoder in [
            &EnglishPhoneticEncoder as &dyn PhoneticEncoder,
            &RussianPhoneticEncoder,
        ] {
            for text in [
                "alpha knight",
                "night watch",
                "s ship",
                "весь отряд атакуй",
                "альфа за мной",
                "ё ж щ 1🙂",
            ] {
                let tokens: Vec<_> = text.split_whitespace().collect();
                let mut input = InputSegments::new(text, encoder);
                for start in 0..tokens.len() {
                    for end in start + 1..=tokens.len() {
                        let joined = tokens[start..end].join(" ");
                        let span = input.get(start, end);
                        assert_eq!(span.text, joined);
                        assert_eq!(span.phonemes, encoder.encode(&joined));
                        assert_eq!(span.word_count, end - start);
                    }
                }
            }
        }
        assert_ne!(
            EnglishPhoneticEncoder.encode("alpha knight"),
            EnglishPhoneticEncoder.encode("alphaknight")
        );
    }
}
