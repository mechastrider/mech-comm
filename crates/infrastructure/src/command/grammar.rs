use std::collections::HashSet;

use mech_comm_domain::{CommandNode, SubjectDirectiveDirective, SubjectDirectiveSubject};

pub fn whole_command_phrases(nodes: &[CommandNode]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for node in nodes {
        for phrase in expand_node_phrases(node) {
            let normalized = normalize_phrase(&phrase);
            if !normalized.is_empty() && seen.insert(normalized.clone()) {
                out.push(normalized);
            }
        }
    }

    out.sort();
    out
}

fn expand_node_phrases(node: &CommandNode) -> Vec<Vec<String>> {
    match node {
        CommandNode::Leaf {
            phrase_variations, ..
        } => phrase_variations
            .iter()
            .map(|phrase| phrase.split_whitespace().map(String::from).collect())
            .filter(|words: &Vec<String>| !words.is_empty())
            .collect(),
        CommandNode::OneOf { children, .. } => {
            let mut result = Vec::new();
            for child in children {
                result.extend(expand_node_phrases(child));
            }
            result
        }
        CommandNode::Sequence { children, .. } => {
            let mut result: Vec<Vec<String>> = vec![Vec::new()];
            for child in children {
                let child_phrases = expand_node_phrases(child);
                let mut next = Vec::new();
                for prefix in &result {
                    for child_phrase in &child_phrases {
                        let mut combined = prefix.clone();
                        combined.extend(child_phrase.clone());
                        next.push(combined);
                    }
                }
                result = next;
            }
            result
        }
        CommandNode::SubjectDirective {
            max_subjects,
            subject_noise_words,
            subjects,
            directives,
            ..
        } => expand_subject_directive_phrases(
            *max_subjects,
            subject_noise_words,
            subjects,
            directives,
        ),
    }
}

fn phrase_words(phrase: &str) -> Vec<String> {
    phrase.split_whitespace().map(String::from).collect()
}

fn subject_index_permutations(total: usize, len: usize) -> Vec<Vec<usize>> {
    fn rec(
        total: usize,
        len: usize,
        current: &mut Vec<usize>,
        used: &mut HashSet<usize>,
        out: &mut Vec<Vec<usize>>,
    ) {
        if current.len() == len {
            out.push(current.clone());
            return;
        }
        for idx in 0..total {
            if used.contains(&idx) {
                continue;
            }
            used.insert(idx);
            current.push(idx);
            rec(total, len, current, used, out);
            current.pop();
            used.remove(&idx);
        }
    }

    let mut out = Vec::new();
    rec(total, len, &mut Vec::new(), &mut HashSet::new(), &mut out);
    out
}

fn subject_index_combinations(total: usize, len: usize) -> Vec<Vec<usize>> {
    fn rec(
        total: usize,
        len: usize,
        start: usize,
        current: &mut Vec<usize>,
        out: &mut Vec<Vec<usize>>,
    ) {
        if current.len() == len {
            out.push(current.clone());
            return;
        }
        for idx in start..total {
            current.push(idx);
            rec(total, len, idx + 1, current, out);
            current.pop();
        }
    }

    let mut out = Vec::new();
    rec(total, len, 0, &mut Vec::new(), &mut out);
    out
}

fn subject_index_orders(total: usize, len: usize) -> Vec<Vec<usize>> {
    if len <= 2 {
        subject_index_permutations(total, len)
    } else {
        subject_index_combinations(total, len)
    }
}

fn subject_phrase_combinations(subjects: &[&SubjectDirectiveSubject]) -> Vec<Vec<Vec<String>>> {
    let mut result: Vec<Vec<Vec<String>>> = vec![Vec::new()];
    for subject in subjects {
        let variants: Vec<Vec<String>> = subject
            .phrase_variations
            .iter()
            .map(|phrase| phrase_words(phrase))
            .filter(|words| !words.is_empty())
            .collect();
        let mut next = Vec::new();
        for prefix in &result {
            for variant in &variants {
                let mut combined = prefix.clone();
                combined.push(variant.clone());
                next.push(combined);
            }
        }
        result = next;
    }
    result
}

fn separator_options(subject_noise_words: &[String]) -> Vec<Vec<String>> {
    let mut options = vec![Vec::new()];
    options.extend(
        subject_noise_words
            .iter()
            .map(|word| phrase_words(word))
            .filter(|words| !words.is_empty()),
    );
    options
}

fn directive_allows_subject(
    directive: &SubjectDirectiveDirective,
    subject: &SubjectDirectiveSubject,
) -> bool {
    subject
        .groups
        .iter()
        .any(|group| directive.allowed_subject_groups.contains(group))
}

fn expand_subject_phrase_with_separators(
    subject_phrases: &[Vec<String>],
    separators: &[Vec<String>],
) -> Vec<Vec<String>> {
    let mut result = vec![subject_phrases[0].clone()];
    for subject_phrase in subject_phrases.iter().skip(1) {
        let mut next = Vec::new();
        for prefix in &result {
            for separator in separators {
                let mut combined = prefix.clone();
                combined.extend(separator.clone());
                combined.extend(subject_phrase.clone());
                next.push(combined);
            }
        }
        result = next;
    }
    result
}

fn expand_subject_directive_phrases(
    max_subjects: usize,
    subject_noise_words: &[String],
    subjects: &[SubjectDirectiveSubject],
    directives: &[SubjectDirectiveDirective],
) -> Vec<Vec<String>> {
    let separators = separator_options(subject_noise_words);
    let mut result = Vec::new();

    for subject_count in 1..=max_subjects.min(subjects.len()) {
        for indices in subject_index_orders(subjects.len(), subject_count) {
            let selected: Vec<&SubjectDirectiveSubject> =
                indices.iter().map(|idx| &subjects[*idx]).collect();
            if subject_count > 1 && selected.iter().any(|subject| !subject.can_combine) {
                continue;
            }

            for directive in directives {
                if !selected
                    .iter()
                    .all(|subject| directive_allows_subject(directive, subject))
                {
                    continue;
                }
                for subject_phrase_combo in subject_phrase_combinations(&selected) {
                    for phrase in
                        expand_subject_phrase_with_separators(&subject_phrase_combo, &separators)
                    {
                        for directive_phrase in &directive.phrase_variations {
                            let directive_words = phrase_words(directive_phrase);
                            if directive_words.is_empty() {
                                continue;
                            }
                            let mut combined = phrase.clone();
                            combined.extend(directive_words);
                            result.push(combined);
                        }
                    }
                }
            }
        }
    }

    result
}

fn normalize_phrase(words: &[String]) -> String {
    words
        .iter()
        .flat_map(|word| {
            word.to_lowercase()
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { ' ' })
                .collect::<String>()
                .split_whitespace()
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::{
        CommandAction, CommandNode, SubjectDirectiveDirective, SubjectDirectiveSubject,
    };

    #[test]
    fn expands_only_whole_sequence_phrases() {
        let node = CommandNode::sequence(
            "order",
            vec![
                CommandNode::leaf(
                    "subject",
                    vec!["отряд".into(), "чарли".into()],
                    CommandAction::key_press("f1"),
                    1,
                    "",
                )
                .unwrap(),
                CommandNode::leaf(
                    "attack",
                    vec!["атакуй цель".into()],
                    CommandAction::key_press("f2"),
                    1,
                    "",
                )
                .unwrap(),
            ],
        )
        .unwrap();

        let phrases = whole_command_phrases(&[node]);

        assert_eq!(phrases, vec!["отряд атакуй цель", "чарли атакуй цель"]);
    }

    #[test]
    fn keeps_root_leaf_phrases() {
        let node = CommandNode::leaf(
            "cancel",
            vec!["отмена".into()],
            CommandAction::key_press("f5"),
            1,
            "",
        )
        .unwrap();

        assert_eq!(whole_command_phrases(&[node]), vec!["отмена"]);
    }

    #[test]
    fn expands_subject_directive_with_optional_noise() {
        let node = CommandNode::subject_directive(
            "order",
            2,
            vec!["и".into()],
            vec![
                SubjectDirectiveSubject::new(
                    "alpha",
                    vec!["альфа".into()],
                    Some(CommandAction::key_press("f2")),
                    1,
                    "",
                    vec!["lancemate".into()],
                    true,
                )
                .unwrap(),
                SubjectDirectiveSubject::new(
                    "charlie",
                    vec!["чарли".into()],
                    Some(CommandAction::key_press("f4")),
                    1,
                    "",
                    vec!["lancemate".into()],
                    true,
                )
                .unwrap(),
            ],
            vec![SubjectDirectiveDirective::new(
                "attack",
                vec!["атакуйте".into()],
                CommandAction::key_press("f1"),
                2,
                "",
                vec!["lancemate".into()],
            )
            .unwrap()],
        )
        .unwrap();

        let phrases = whole_command_phrases(&[node]);

        assert!(phrases.contains(&"альфа чарли атакуйте".to_string()));
        assert!(phrases.contains(&"альфа и чарли атакуйте".to_string()));
    }
}
