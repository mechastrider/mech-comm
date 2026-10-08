use super::*;

pub(super) struct IndexedPhrase {
    pub phoneme_key: Box<str>,
    pub phoneme_len: usize,
    pub phrase_len: usize,
    pub word_count: usize,
    pub root_priority: u32,
    pub reject_subject_context_outside_span: bool,
    layout: usize,
    fragments: Box<[usize]>,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct PhraseLayout {
    root_id: String,
    leaf_ids: Vec<String>,
}

#[derive(Default)]
pub(super) struct PhraseStorage {
    fragments: Vec<PhraseFragment>,
    fragment_ids: HashMap<Vec<String>, usize>,
    layouts: Vec<PhraseLayout>,
    layout_ids: HashMap<PhraseLayout, usize>,
}

struct PhraseFragment {
    words: Vec<String>,
    prepared: PreparedPhrase,
}

impl PhraseStorage {
    pub fn insert(
        &mut self,
        root_id: &str,
        root_priority: u32,
        expansion: NodeExpansion,
        encoder: &dyn PhoneticEncoder,
    ) -> IndexedPhrase {
        let word_count = expansion.phrase_parts.len();
        let phrase_len = expansion
            .phrase_parts
            .iter()
            .map(String::len)
            .sum::<usize>()
            + word_count.saturating_sub(1);
        let phoneme_key = encoder.encode(&expansion.phrase_parts.join(""));
        let phoneme_len = phoneme_key.chars().count();
        let layout = PhraseLayout {
            root_id: root_id.to_owned(),
            leaf_ids: expansion.leaf_ids,
        };
        let layout_id = if let Some(id) = self.layout_ids.get(&layout) {
            *id
        } else {
            let id = self.layouts.len();
            self.layouts.push(layout.clone());
            self.layout_ids.insert(layout, id);
            id
        };
        let fragments = expansion
            .leaf_phrases
            .into_iter()
            .map(|words| {
                if let Some(id) = self.fragment_ids.get(&words) {
                    *id
                } else {
                    let id = self.fragments.len();
                    self.fragments.push(PhraseFragment {
                        prepared: PreparedPhrase::new(words.join(" "), words.len(), encoder),
                        words: words.clone(),
                    });
                    self.fragment_ids.insert(words, id);
                    id
                }
            })
            .collect();

        IndexedPhrase {
            phoneme_key: phoneme_key.into_boxed_str(),
            phoneme_len,
            phrase_len,
            word_count,
            root_priority,
            reject_subject_context_outside_span: expansion.reject_subject_context_outside_span,
            layout: layout_id,
            fragments,
        }
    }

    pub fn matches(&self, phrase: &IndexedPhrase, root_id: &str, words: &[String]) -> bool {
        self.layouts[phrase.layout].root_id == root_id
            && phrase.word_count == words.len()
            && phrase
                .fragments
                .iter()
                .flat_map(|id| self.fragments[*id].words.iter())
                .eq(words.iter())
    }

    pub fn leaf_ids(&self, phrase: &IndexedPhrase) -> &[String] {
        &self.layouts[phrase.layout].leaf_ids
    }

    fn materialize(&self, indexed: &IndexedPhrase) -> ExpandedPhrase<'_> {
        let layout = &self.layouts[indexed.layout];
        let leaf_phrases = indexed
            .fragments
            .iter()
            .map(|id| &self.fragments[*id].prepared)
            .collect();
        let words: Vec<&str> = indexed
            .fragments
            .iter()
            .flat_map(|id| self.fragments[*id].words.iter().map(String::as_str))
            .collect();
        ExpandedPhrase {
            phrase: words.join(" "),
            phrase_no_spaces: words.join(""),
            root_id: layout.root_id.clone(),
            leaf_ids: layout.leaf_ids.clone(),
            leaf_phrases,
            word_count: indexed.word_count,
            reject_subject_context_outside_span: indexed.reject_subject_context_outside_span,
        }
    }
}

impl CommandIndex {
    pub(super) fn expanded_phrase(&self, index: usize) -> ExpandedPhrase<'_> {
        self.phrase_storage
            .materialize(&self.expanded_phrases[index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mech_comm_domain::{CommandAction, SubjectDirectiveDirective, SubjectDirectiveSubject};

    #[test]
    fn prepared_fragments_are_encoded_once_and_borrowed_by_candidates() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct CountingEncoder(AtomicUsize);
        impl PhoneticEncoder for CountingEncoder {
            fn encode(&self, text: &str) -> String {
                if text == "alpha knight" {
                    self.0.fetch_add(1, Ordering::Relaxed);
                }
                EnglishPhoneticEncoder.encode(text)
            }
        }
        let encoder = CountingEncoder(AtomicUsize::new(0));
        let mut storage = PhraseStorage::default();
        let phrases: Vec<_> = ["attack", "follow"]
            .into_iter()
            .map(|directive| {
                storage.insert(
                    "order",
                    1,
                    NodeExpansion {
                        phrase_parts: vec!["alpha".into(), "knight".into(), directive.into()],
                        leaf_ids: vec!["address".into(), directive.into()],
                        leaf_phrases: vec![
                            vec!["alpha".into(), "knight".into()],
                            vec![directive.into()],
                        ],
                        reject_subject_context_outside_span: false,
                    },
                    &encoder,
                )
            })
            .collect();
        for _ in 0..2 {
            let first = storage.materialize(&phrases[0]);
            let second = storage.materialize(&phrases[1]);
            let leaf = first.leaf_phrases[0];
            assert!(std::ptr::eq(leaf, second.leaf_phrases[0]));
            assert_eq!(leaf.text, "alpha knight");
            assert_eq!(leaf.word_count, 2);
            assert_eq!(leaf.phonemes, EnglishPhoneticEncoder.encode("alpha knight"));
            assert_ne!(leaf.phonemes, EnglishPhoneticEncoder.encode("alphaknight"));
        }
        assert_eq!(encoder.0.load(Ordering::Relaxed), 1);
        assert_eq!(storage.fragments.len(), 3);
    }

    #[test]
    fn compact_index_preserves_subject_order_separators_and_actions() {
        let subjects = [("one", vec!["альфа", "мия"]), ("two", vec!["браво"])]
            .into_iter()
            .map(|(id, phrases)| {
                SubjectDirectiveSubject::new(
                    id,
                    phrases.into_iter().map(str::to_owned).collect(),
                    Some(CommandAction::key_press(id)),
                    1,
                    "",
                    vec!["star".into()],
                    true,
                )
                .unwrap()
            })
            .collect();
        let directive = SubjectDirectiveDirective::new(
            "attack",
            vec!["атакуй".into()],
            CommandAction::key_press("f1"),
            2,
            "",
            vec!["star".into()],
        )
        .unwrap();
        let node =
            CommandNode::subject_directive("order", 2, vec!["и".into()], subjects, vec![directive])
                .unwrap();
        let index = index::build_index(&[node], &RussianPhoneticEncoder, Language::Ru);
        let phrases: Vec<_> = (0..index.expanded_phrases.len())
            .map(|i| index.expanded_phrase(i).phrase)
            .collect();
        assert_eq!(
            phrases,
            [
                "альфа атакуй",
                "мия атакуй",
                "браво атакуй",
                "альфа браво атакуй",
                "альфа и браво атакуй",
                "мия браво атакуй",
                "мия и браво атакуй",
                "браво альфа атакуй",
                "браво и альфа атакуй",
                "браво мия атакуй",
                "браво и мия атакуй",
            ]
        );
        let combined = index.expanded_phrase(6);
        assert_eq!(combined.root_id, "order");
        assert_eq!(combined.phrase_no_spaces, "мияибравоатакуй");
        assert_eq!(combined.leaf_ids, ["one", "attack", "two", "attack"]);
        assert_eq!(
            combined
                .leaf_phrases
                .iter()
                .map(|leaf| leaf.text.as_str())
                .collect::<Vec<_>>(),
            ["мия", "и браво", "атакуй"]
        );
        assert!(combined.reject_subject_context_outside_span);
        assert_eq!(
            index.expanded_phrase(10).leaf_ids,
            ["two", "attack", "one", "attack"]
        );
        for (i, compact) in index.expanded_phrases.iter().enumerate() {
            let full = index.expanded_phrase(i);
            assert_eq!(compact.phrase_len, full.phrase.len());
            assert_eq!(compact.word_count, full.phrase.split_whitespace().count());
            assert_eq!(
                compact.phoneme_key.as_ref(),
                RussianPhoneticEncoder.encode(&full.phrase_no_spaces)
            );
            assert_eq!(compact.phoneme_len, compact.phoneme_key.chars().count());
            assert_eq!(compact.root_priority, 2);
        }
        assert_eq!(index.phrase_storage.layouts.len(), 4);
        assert_eq!(index.phrase_storage.fragments.len(), 7);
    }

    #[test]
    fn nested_sequences_keep_cartesian_order_and_leaf_boundaries() {
        let leaf = |id: &str, phrases: &[&str]| {
            CommandNode::leaf(
                id,
                phrases.iter().map(|p| (*p).to_owned()).collect(),
                CommandAction::key_press(id),
                0,
                "",
            )
            .unwrap()
        };
        let choices = CommandNode::one_of(
            "choice",
            vec![
                leaf("attack", &["атакуй", "огонь"]),
                CommandNode::sequence(
                    "follow",
                    vec![leaf("prefix", &["за"]), leaf("suffix", &["мной"])],
                )
                .unwrap(),
            ],
        )
        .unwrap();
        let sequence =
            CommandNode::sequence("order", vec![leaf("address", &["отряд", "всем"]), choices])
                .unwrap();
        let index = index::build_index(&[sequence], &RussianPhoneticEncoder, Language::Ru);
        let phrases: Vec<_> = (0..index.expanded_phrases.len())
            .map(|i| index.expanded_phrase(i).phrase)
            .collect();
        assert_eq!(
            phrases,
            [
                "отряд атакуй",
                "отряд огонь",
                "отряд за мной",
                "всем атакуй",
                "всем огонь",
                "всем за мной"
            ]
        );
        let follow = index.expanded_phrase(5);
        assert_eq!(follow.leaf_ids, ["address", "prefix", "suffix"]);
        assert_eq!(
            follow
                .leaf_phrases
                .iter()
                .map(|leaf| leaf.text.as_str())
                .collect::<Vec<_>>(),
            ["всем", "за", "мной"]
        );
        assert!(!follow.reject_subject_context_outside_span);
    }
}
