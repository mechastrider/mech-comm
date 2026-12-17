use super::{Character, NameAccuracy, Settings};

pub trait CharacterNameMatcher: Send {
    fn prepare(&mut self, cast: &[Character]);
    fn find(&self, input: &str, accuracy: NameAccuracy) -> Option<NameMatch>;
}

#[derive(Debug, PartialEq)]
pub struct NameMatch {
    /// Index in the catalogue passed to prepare. None means a tie between characters.
    pub character: Option<usize>,
    pub words: usize,
    pub exact: bool,
}

pub(super) struct Target<'a> {
    pub person: Option<&'a Character>,
    pub question: &'a str,
    pub explicit: bool,
    pub ambiguous: bool,
    pub heard_name: Option<&'a str>,
}

fn separator(c: char) -> bool {
    c.is_whitespace() || ",.:;!?—–-…".contains(c)
}

pub fn name_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(separator).filter(|s| !s.is_empty())
}

fn keyword_prefix<'a>(mut text: &'a str, phrase: &str) -> Option<&'a str> {
    let mut matched = false;
    for word in name_words(phrase) {
        text = text.trim_start_matches(separator);
        let end = text.find(separator).unwrap_or(text.len());
        if text[..end].to_lowercase() != word.to_lowercase() {
            return None;
        }
        matched = true;
        text = &text[end..];
    }
    matched.then(|| text.trim_start_matches(separator))
}

pub(super) fn identify<'a>(
    settings: &Settings,
    cast: &'a [Character],
    matcher: &dyn CharacterNameMatcher,
    text: &'a str,
) -> Option<Target<'a>> {
    let rest = keyword_prefix(text, &settings.keyword);
    if rest.is_none() && !settings.by_name {
        return None;
    }
    let input = rest.unwrap_or(text).trim_start_matches(separator);
    let Some(found) = matcher.find(input, settings.name_accuracy) else {
        return rest.map(|question| Target {
            person: None,
            question,
            explicit: true,
            ambiguous: false,
            heard_name: None,
        });
    };
    // Slice the original STT result so normalization never rewrites the question.
    let mut tail = input;
    for _ in 0..found.words {
        tail = tail.trim_start_matches(separator);
        tail = &tail[tail.find(separator).unwrap_or(tail.len())..];
    }
    Some(Target {
        person: found.character.and_then(|i| cast.get(i)),
        question: tail.trim_start_matches(separator),
        explicit: rest.is_some(),
        ambiguous: found.character.is_none(),
        heard_name: (!found.exact || found.character.is_none())
            .then_some(&input[..input.len() - tail.len()]),
    })
}
