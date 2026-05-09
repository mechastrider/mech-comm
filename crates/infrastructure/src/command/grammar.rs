use std::collections::HashSet;

use mech_comm_domain::CommandNode;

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
    }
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
    use mech_comm_domain::{CommandAction, CommandNode};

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
}
