use super::{Character, Settings};

pub(super) struct Target<'a> {
    pub person: Option<&'a Character>,
    pub question: &'a str,
    pub explicit: bool,
    pub ambiguous: bool,
}

fn separator(c: char) -> bool {
    c.is_whitespace() || ",.:;!?—–-…".contains(c)
}

fn prefix<'a>(mut text: &'a str, phrase: &str) -> Option<&'a str> {
    let mut matched = false;
    for word in phrase.split(separator).filter(|s| !s.is_empty()) {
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
    text: &'a str,
) -> Option<Target<'a>> {
    let rest = prefix(text, &settings.keyword);
    if rest.is_none() && !settings.by_name {
        return None;
    }
    let input = rest.unwrap_or(text);
    let mut target = Target {
        person: None,
        question: input,
        explicit: rest.is_some(),
        ambiguous: false,
    };
    for person in cast {
        for alias in &person.voice_names {
            let Some(question) = prefix(input, alias) else {
                continue;
            };
            if question.len() < target.question.len() {
                target.person = Some(person);
                target.question = question;
                target.ambiguous = false;
            } else if question.len() == target.question.len()
                && target.person.is_some_and(|p| p.id != person.id)
            {
                target.ambiguous = true;
            }
        }
    }
    (target.explicit || target.person.is_some()).then_some(target)
}
