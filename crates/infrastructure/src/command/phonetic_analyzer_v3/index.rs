use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use mech_comm_domain::{SubjectDirectiveDirective, SubjectDirectiveSubject};

use super::confusion::{confusion_patterns, slot_subject_confusion_patterns};
use super::*;

fn hash_command_tree(nodes: &[CommandNode], hasher: &mut DefaultHasher) {
    for node in nodes {
        hash_node(node, hasher);
    }
}

fn hash_node(node: &CommandNode, hasher: &mut DefaultHasher) {
    match node {
        CommandNode::Leaf {
            id,
            phrase_variations,
            priority,
            ..
        } => {
            0u8.hash(hasher);
            id.hash(hasher);
            priority.hash(hasher);
            for p in phrase_variations {
                p.hash(hasher);
            }
        }
        CommandNode::Sequence { id, children, .. } => {
            1u8.hash(hasher);
            id.hash(hasher);
            hash_command_tree(children, hasher);
        }
        CommandNode::OneOf { id, children, .. } => {
            2u8.hash(hasher);
            id.hash(hasher);
            hash_command_tree(children, hasher);
        }
        CommandNode::SubjectDirective {
            id,
            max_subjects,
            subject_noise_words,
            subjects,
            directives,
            ..
        } => {
            3u8.hash(hasher);
            id.hash(hasher);
            max_subjects.hash(hasher);
            for word in subject_noise_words {
                word.hash(hasher);
            }
            for subject in subjects {
                subject.id.hash(hasher);
                subject.priority.hash(hasher);
                subject.can_combine.hash(hasher);
                for phrase in &subject.phrase_variations {
                    phrase.hash(hasher);
                }
                for group in &subject.groups {
                    group.hash(hasher);
                }
            }
            for directive in directives {
                directive.id.hash(hasher);
                directive.priority.hash(hasher);
                for phrase in &directive.phrase_variations {
                    phrase.hash(hasher);
                }
                for group in &directive.allowed_subject_groups {
                    group.hash(hasher);
                }
            }
        }
    }
}

pub(super) fn fingerprint_nodes(nodes: &[CommandNode]) -> u64 {
    let mut h = DefaultHasher::new();
    nodes.len().hash(&mut h);
    hash_command_tree(nodes, &mut h);
    h.finish()
}

fn node_id_and_priority(node: &CommandNode) -> (String, u32) {
    match node {
        CommandNode::Leaf { id, priority, .. } => (id.clone(), *priority),
        CommandNode::Sequence { id, children, .. } | CommandNode::OneOf { id, children, .. } => {
            let max_prio = children
                .iter()
                .map(|c| node_id_and_priority(c).1)
                .max()
                .unwrap_or(0);
            (id.clone(), max_prio)
        }
        CommandNode::SubjectDirective {
            id,
            subjects,
            directives,
            ..
        } => {
            let max_prio = subjects
                .iter()
                .map(|s| s.priority)
                .chain(directives.iter().map(|d| d.priority))
                .max()
                .unwrap_or(0);
            (id.clone(), max_prio)
        }
    }
}

fn phrase_words(phrase: &str) -> Vec<String> {
    phrase.split_whitespace().map(String::from).collect()
}

fn slot_phrase_from_words(words: Vec<String>, encoder: &dyn PhoneticEncoder) -> Option<SlotPhrase> {
    if words.is_empty() {
        return None;
    }

    let text_no_spaces = words.join("");
    let phonemes = encoder.encode(&text_no_spaces);
    Some(SlotPhrase {
        tokens: words,
        text_no_spaces,
        phonemes,
    })
}

fn subject_phrase_expansions(subject: &SubjectDirectiveSubject) -> Vec<SubjectPhraseExpansion> {
    subject
        .phrase_variations
        .iter()
        .map(|phrase| SubjectPhraseExpansion {
            id: subject.id.clone(),
            phrase_parts: phrase_words(phrase),
            groups: subject.groups.clone(),
            can_combine: subject.can_combine,
            has_action: subject.action.is_some(),
        })
        .filter(|expansion| !expansion.phrase_parts.is_empty())
        .collect()
}

fn directive_phrase_expansions(
    directive: &SubjectDirectiveDirective,
) -> Vec<DirectivePhraseExpansion> {
    directive
        .phrase_variations
        .iter()
        .map(|phrase| DirectivePhraseExpansion {
            id: directive.id.clone(),
            phrase_parts: phrase_words(phrase),
            allowed_subject_groups: directive.allowed_subject_groups.clone(),
        })
        .filter(|expansion| !expansion.phrase_parts.is_empty())
        .collect()
}

fn directive_allows_subject(
    directive: &DirectivePhraseExpansion,
    subject: &SubjectPhraseExpansion,
) -> bool {
    subject
        .groups
        .iter()
        .any(|group| directive.allowed_subject_groups.contains(group))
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

fn subject_phrase_combinations(
    selected: &[Vec<SubjectPhraseExpansion>],
) -> Vec<Vec<SubjectPhraseExpansion>> {
    let mut result: Vec<Vec<SubjectPhraseExpansion>> = vec![Vec::new()];
    for variants in selected {
        let mut next = Vec::new();
        for prefix in &result {
            for variant in variants {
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

fn build_subject_directive_expansion(
    subjects: &[SubjectPhraseExpansion],
    directive: &DirectivePhraseExpansion,
    separators: &[Vec<String>],
) -> Vec<NodeExpansion> {
    let mut result: Vec<NodeExpansion> = vec![NodeExpansion {
        phrase_parts: subjects[0].phrase_parts.clone(),
        leaf_ids: Vec::new(),
        leaf_phrases: vec![subjects[0].phrase_parts.clone()],
        reject_subject_context_outside_span: true,
    }];

    for subject in subjects.iter().skip(1) {
        let mut next = Vec::new();
        for prefix in &result {
            for separator in separators {
                let mut expansion = prefix.clone();
                let mut leaf_phrase = Vec::new();
                expansion.phrase_parts.extend(separator.clone());
                leaf_phrase.extend(separator.clone());
                expansion.phrase_parts.extend(subject.phrase_parts.clone());
                leaf_phrase.extend(subject.phrase_parts.clone());
                expansion.leaf_phrases.push(leaf_phrase);
                next.push(expansion);
            }
        }
        result = next;
    }

    for expansion in &mut result {
        expansion
            .phrase_parts
            .extend(directive.phrase_parts.clone());
        expansion.leaf_phrases.push(directive.phrase_parts.clone());
        let mut emitted_any_subject_action = false;
        for subject in subjects {
            if subject.has_action {
                expansion.leaf_ids.push(subject.id.clone());
                expansion.leaf_ids.push(directive.id.clone());
                emitted_any_subject_action = true;
            }
        }
        if !emitted_any_subject_action {
            expansion.leaf_ids.push(directive.id.clone());
        }
    }

    result
}

fn expand_subject_directive(
    max_subjects: usize,
    subject_noise_words: &[String],
    subjects: &[SubjectDirectiveSubject],
    directives: &[SubjectDirectiveDirective],
) -> Vec<NodeExpansion> {
    let subject_variants: Vec<Vec<SubjectPhraseExpansion>> =
        subjects.iter().map(subject_phrase_expansions).collect();
    let directive_variants: Vec<DirectivePhraseExpansion> = directives
        .iter()
        .flat_map(directive_phrase_expansions)
        .collect();
    let separators = separator_options(subject_noise_words);
    let mut result = Vec::new();

    for subject_count in 1..=max_subjects.min(subject_variants.len()) {
        for indices in subject_index_orders(subject_variants.len(), subject_count) {
            let selected_variants: Vec<Vec<SubjectPhraseExpansion>> = indices
                .iter()
                .map(|idx| subject_variants[*idx].clone())
                .collect();
            if subject_count > 1
                && selected_variants
                    .iter()
                    .any(|variants| variants.first().is_some_and(|subject| !subject.can_combine))
            {
                continue;
            }
            for subject_combo in subject_phrase_combinations(&selected_variants) {
                for directive in &directive_variants {
                    if !subject_combo
                        .iter()
                        .all(|subject| directive_allows_subject(directive, subject))
                    {
                        continue;
                    }
                    result.extend(build_subject_directive_expansion(
                        &subject_combo,
                        directive,
                        &separators,
                    ));
                }
            }
        }
    }

    result
}

fn expand_node(node: &CommandNode) -> Vec<NodeExpansion> {
    match node {
        CommandNode::Leaf {
            id,
            phrase_variations,
            ..
        } => {
            let id = id.clone();
            phrase_variations
                .iter()
                .map(|phrase| {
                    let words: Vec<String> = phrase.split_whitespace().map(String::from).collect();
                    NodeExpansion {
                        phrase_parts: words.clone(),
                        leaf_ids: vec![id.clone()],
                        leaf_phrases: vec![words],
                        reject_subject_context_outside_span: false,
                    }
                })
                .collect()
        }
        CommandNode::OneOf { children, .. } => {
            let mut result = Vec::new();
            for child in children {
                result.extend(expand_node(child));
            }
            result
        }
        CommandNode::Sequence { children, .. } => {
            let children_expansions: Vec<Vec<NodeExpansion>> =
                children.iter().map(expand_node).collect();

            let mut result = Vec::new();
            let mut stacks: Vec<Vec<usize>> = vec![vec![]];
            for expansions in &children_expansions {
                let mut next = Vec::new();
                for prefix in &stacks {
                    for i in 0..expansions.len() {
                        let mut combined = prefix.clone();
                        combined.push(i);
                        next.push(combined);
                    }
                }
                stacks = next;
            }

            for indices in stacks {
                let mut phrases = Vec::new();
                let mut leaves = Vec::new();
                let mut leaf_phrases = Vec::new();
                let mut reject_subject_context_outside_span = false;
                for (child_idx, expansion_idx) in indices.iter().enumerate() {
                    let expansion = &children_expansions[child_idx][*expansion_idx];
                    phrases.extend(expansion.phrase_parts.clone());
                    leaves.extend(expansion.leaf_ids.clone());
                    leaf_phrases.extend(expansion.leaf_phrases.clone());
                    reject_subject_context_outside_span |=
                        expansion.reject_subject_context_outside_span;
                }
                result.push(NodeExpansion {
                    phrase_parts: phrases,
                    leaf_ids: leaves,
                    leaf_phrases,
                    reject_subject_context_outside_span,
                });
            }

            result
        }
        CommandNode::SubjectDirective {
            max_subjects,
            subject_noise_words,
            subjects,
            directives,
            ..
        } => expand_subject_directive(*max_subjects, subject_noise_words, subjects, directives),
    }
}

fn collect_subject_directive_context_tokens(node: &CommandNode, out: &mut HashSet<String>) {
    match node {
        CommandNode::Leaf { .. } => {}
        CommandNode::Sequence { children, .. } | CommandNode::OneOf { children, .. } => {
            for child in children {
                collect_subject_directive_context_tokens(child, out);
            }
        }
        CommandNode::SubjectDirective {
            subject_noise_words,
            subjects,
            ..
        } => {
            for phrase in subject_noise_words {
                out.extend(phrase_words(phrase));
            }
            for subject in subjects {
                for phrase in &subject.phrase_variations {
                    out.extend(phrase_words(phrase));
                }
            }
        }
    }
}

fn push_unique_slot_phrase(
    out: &mut Vec<SlotPhrase>,
    seen: &mut HashSet<String>,
    phrase: &str,
    encoder: &dyn PhoneticEncoder,
) {
    let words = phrase_words(phrase);
    let key = words.join("\u{1f}");
    if !seen.insert(key) {
        return;
    }

    if let Some(slot_phrase) = slot_phrase_from_words(words, encoder) {
        out.push(slot_phrase);
    }
}

fn collect_subject_directive_slot_phrases(
    node: &CommandNode,
    subject_slots: &mut Vec<SlotPhrase>,
    directive_slots: &mut Vec<SlotPhrase>,
    seen_subject_slots: &mut HashSet<String>,
    seen_directive_slots: &mut HashSet<String>,
    encoder: &dyn PhoneticEncoder,
) {
    match node {
        CommandNode::Leaf { .. } => {}
        CommandNode::Sequence { children, .. } | CommandNode::OneOf { children, .. } => {
            for child in children {
                collect_subject_directive_slot_phrases(
                    child,
                    subject_slots,
                    directive_slots,
                    seen_subject_slots,
                    seen_directive_slots,
                    encoder,
                );
            }
        }
        CommandNode::SubjectDirective {
            subjects,
            directives,
            ..
        } => {
            for subject in subjects {
                for phrase in &subject.phrase_variations {
                    push_unique_slot_phrase(subject_slots, seen_subject_slots, phrase, encoder);
                }
            }
            for directive in directives {
                for phrase in &directive.phrase_variations {
                    push_unique_slot_phrase(directive_slots, seen_directive_slots, phrase, encoder);
                }
            }
        }
    }
}

pub(super) fn build_index(
    nodes: &[CommandNode],
    encoder: &dyn PhoneticEncoder,
    lang: Language,
) -> CommandIndex {
    let mut expanded_phrases = Vec::new();
    let mut expanded_by_word_count: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut subject_directive_context_tokens = HashSet::new();
    let mut subject_slot_phrases = Vec::new();
    let mut directive_slot_phrases = Vec::new();
    let mut seen_subject_slots = HashSet::new();
    let mut seen_directive_slots = HashSet::new();

    for node in nodes {
        collect_subject_directive_context_tokens(node, &mut subject_directive_context_tokens);
        collect_subject_directive_slot_phrases(
            node,
            &mut subject_slot_phrases,
            &mut directive_slot_phrases,
            &mut seen_subject_slots,
            &mut seen_directive_slots,
            encoder,
        );
        let expansions = expand_node(node);
        let (root_id, root_priority) = node_id_and_priority(node);
        for expansion in expansions {
            let phrase_parts = expansion.phrase_parts;
            let phrase = phrase_parts.join(" ");
            let phrase_no_spaces: String = phrase_parts.join("");
            let phoneme_key = encoder.encode(&phrase_no_spaces);
            let phoneme_len = phoneme_key.chars().count();
            let word_count = phrase_parts.len();
            let expanded_idx = expanded_phrases.len();
            expanded_by_word_count
                .entry(word_count)
                .or_default()
                .push(expanded_idx);
            expanded_phrases.push(ExpandedPhrase {
                phrase,
                phrase_no_spaces,
                phoneme_key,
                phoneme_len,
                root_id: root_id.clone(),
                root_priority,
                leaf_ids: expansion.leaf_ids,
                leaf_phrases: expansion
                    .leaf_phrases
                    .iter()
                    .map(|tokens| PreparedPhrase::new(tokens.join(" "), tokens.len(), encoder))
                    .collect(),
                word_count,
                reject_subject_context_outside_span: expansion.reject_subject_context_outside_span,
            });
        }
    }
    // Short "address everyone" aliases that the greedy expansion cannot
    // derive from the profile itself; Russian-specific.
    if lang == Language::Ru {
        subject_directive_context_tokens.insert("все".to_string());

        add_exact_compound_alias(
            &mut expanded_phrases,
            &mut expanded_by_word_count,
            encoder,
            ExactCompoundAlias {
                phrase_parts: &["все", "за", "мной"],
                root_id: "order",
                leaf_ids: &["to_all_lance", "follow_me"],
                leaf_phrases: &[&["все"], &["за", "мной"]],
                root_priority: 0,
                reject_subject_context_outside_span: true,
            },
        );
        add_exact_compound_alias(
            &mut expanded_phrases,
            &mut expanded_by_word_count,
            encoder,
            ExactCompoundAlias {
                phrase_parts: &["все", "ко", "мне"],
                root_id: "order",
                leaf_ids: &["to_all_lance", "follow_me"],
                leaf_phrases: &[&["все"], &["ко", "мне"]],
                root_priority: 0,
                reject_subject_context_outside_span: true,
            },
        );
    }

    let confusion = confusion_patterns(lang);
    let subject_directive_context_alias_tokens: HashSet<String> = confusion
        .iter()
        .filter(|pattern| pattern.from.len() == 1 && pattern.to.len() == 1)
        .filter(|pattern| subject_directive_context_tokens.contains(pattern.to[0]))
        .map(|pattern| pattern.from[0].to_string())
        .collect();

    CommandIndex {
        expanded_phrases,
        expanded_by_word_count,
        subject_directive_context_tokens,
        subject_directive_context_alias_tokens,
        subject_slot_phrases,
        directive_slot_phrases,
        confusion_patterns: ConfusionIndex::new(confusion),
        slot_subject_confusion_patterns: ConfusionIndex::new(slot_subject_confusion_patterns(lang)),
    }
}

struct ExactCompoundAlias {
    phrase_parts: &'static [&'static str],
    root_id: &'static str,
    leaf_ids: &'static [&'static str],
    leaf_phrases: &'static [&'static [&'static str]],
    root_priority: u32,
    reject_subject_context_outside_span: bool,
}

fn add_exact_compound_alias(
    expanded_phrases: &mut Vec<ExpandedPhrase>,
    expanded_by_word_count: &mut HashMap<usize, Vec<usize>>,
    encoder: &dyn PhoneticEncoder,
    alias: ExactCompoundAlias,
) {
    if alias.leaf_ids.is_empty()
        || !alias.leaf_ids.iter().all(|leaf_id| {
            expanded_phrases
                .iter()
                .any(|phrase| phrase.leaf_ids.iter().any(|id| id == leaf_id))
        })
    {
        return;
    }

    let phrase_parts: Vec<String> = alias
        .phrase_parts
        .iter()
        .map(|part| (*part).to_string())
        .collect();
    let phrase = phrase_parts.join(" ");
    if expanded_phrases
        .iter()
        .any(|expanded| expanded.root_id == alias.root_id && expanded.phrase == phrase)
    {
        return;
    }

    let phrase_no_spaces = phrase_parts.join("");
    let phoneme_key = encoder.encode(&phrase_no_spaces);
    let phoneme_len = phoneme_key.chars().count();
    let word_count = phrase_parts.len();
    let expanded_idx = expanded_phrases.len();
    expanded_by_word_count
        .entry(word_count)
        .or_default()
        .push(expanded_idx);
    expanded_phrases.push(ExpandedPhrase {
        phrase,
        phrase_no_spaces: phrase_no_spaces.clone(),
        phoneme_key,
        phoneme_len,
        root_id: alias.root_id.to_string(),
        root_priority: alias.root_priority,
        leaf_ids: alias
            .leaf_ids
            .iter()
            .map(|leaf_id| (*leaf_id).to_string())
            .collect(),
        leaf_phrases: alias
            .leaf_phrases
            .iter()
            .map(|tokens| PreparedPhrase::new(tokens.join(" "), tokens.len(), encoder))
            .collect(),
        word_count,
        reject_subject_context_outside_span: alias.reject_subject_context_outside_span,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::{CommandAction, CommandDisplayMetadata};

    #[test]
    fn display_metadata_does_not_change_command_tree_fingerprint() {
        let plain = CommandNode::leaf(
            "night_vision",
            vec!["ночное видение".into()],
            CommandAction::key_press("n"),
            0,
            "",
        )
        .unwrap();
        let decorated = plain.clone().with_display(CommandDisplayMetadata::new(
            Some("Ночное видение".into()),
            Some("Переключает ночное видение.".into()),
            Some("Системы меха".into()),
        ));

        assert_eq!(fingerprint_nodes(&[plain]), fingerprint_nodes(&[decorated]));
    }
}
