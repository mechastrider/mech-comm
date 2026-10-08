use super::config::*;
use super::*;

impl PhoneticCommandAnalyzerV3 {
    pub(super) fn slot_phrase_similarity_encoded(
        text_no_spaces: &str,
        input_phonemes: &str,
        slot: &SlotPhrase,
    ) -> f32 {
        let text_sim = levenshtein_similarity(text_no_spaces, &slot.text_no_spaces);
        let phoneme_sim = levenshtein_similarity(input_phonemes, &slot.phonemes);
        text_sim.max(phoneme_sim)
    }

    pub(super) fn has_directive_slot_context(
        index: &CommandIndex,
        tokens: &[String],
        replacement_start: usize,
        replacement_end: usize,
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        index.directive_slot_phrases.iter().any(|directive| {
            let directive_len = directive.tokens.len();
            if directive_len == 0 || directive_len > tokens.len() {
                return false;
            }

            (0..=tokens.len() - directive_len).any(|start| {
                let end = start + directive_len;
                if start < replacement_end && replacement_start < end {
                    return false;
                }

                let text_no_spaces = tokens[start..end].join("");
                let input_phonemes = encoder.encode(&text_no_spaces);
                let similarity = Self::slot_phrase_similarity_encoded(
                    &text_no_spaces,
                    &input_phonemes,
                    directive,
                );
                similarity >= SLOT_DIRECTIVE_CONTEXT_MIN_SIMILARITY
            })
        })
    }

    pub(super) fn has_any_directive_slot_context(
        index: &CommandIndex,
        tokens: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        index.directive_slot_phrases.iter().any(|directive| {
            let directive_len = directive.tokens.len();
            if directive_len == 0 || directive_len > tokens.len() {
                return false;
            }

            (0..=tokens.len() - directive_len).any(|start| {
                let end = start + directive_len;
                let text_no_spaces = tokens[start..end].join("");
                let input_phonemes = encoder.encode(&text_no_spaces);
                let similarity = Self::slot_phrase_similarity_encoded(
                    &text_no_spaces,
                    &input_phonemes,
                    directive,
                );
                similarity >= SLOT_DIRECTIVE_CONTEXT_MIN_SIMILARITY
            })
        })
    }

    pub(super) fn has_any_loose_directive_slot_context(
        index: &CommandIndex,
        tokens: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        index.directive_slot_phrases.iter().any(|directive| {
            let directive_len = directive.tokens.len();
            if directive_len == 0 || directive_len > tokens.len() {
                return false;
            }

            (0..=tokens.len() - directive_len).any(|start| {
                let end = start + directive_len;
                let text_no_spaces = tokens[start..end].join("");
                let input_phonemes = encoder.encode(&text_no_spaces);
                let similarity = Self::slot_phrase_similarity_encoded(
                    &text_no_spaces,
                    &input_phonemes,
                    directive,
                );
                similarity >= SLOT_DIRECTIVE_NOISE_DROP_MIN_SIMILARITY
            })
        })
    }

    pub(super) fn is_known_subject_context_token(index: &CommandIndex, token: &str) -> bool {
        index.subject_directive_context_tokens.contains(token)
            || index.subject_directive_context_alias_tokens.contains(token)
    }

    pub(super) fn has_subject_slot_context(
        index: &CommandIndex,
        tokens: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        tokens.iter().enumerate().any(|(idx, token)| {
            if Self::is_known_subject_context_token(index, token) {
                return true;
            }

            Self::best_subject_slot_replacement(index, &tokens[idx..idx + 1], encoder).is_some()
        })
    }

    pub(super) fn best_subject_slot_replacement<'a>(
        index: &'a CommandIndex,
        tokens: &[String],
        encoder: &dyn PhoneticEncoder,
    ) -> Option<(&'a SlotPhrase, f32)> {
        let mut best: Option<(&SlotPhrase, f32)> = None;
        let mut runner_up = 0.0_f32;
        let text_no_spaces = tokens.join("");
        let input_phonemes = encoder.encode(&text_no_spaces);

        for subject in &index.subject_slot_phrases {
            if subject.tokens.len() != tokens.len()
                || subject.tokens.len() != 1
                || subject.tokens == tokens
            {
                continue;
            }

            let input_chars = tokens[0].chars().count();
            let subject_chars = subject.tokens[0].chars().count();
            let is_short_input = (SLOT_SUBJECT_SHORT_MIN_TOKEN_CHARS
                ..=SLOT_SUBJECT_SHORT_MAX_TOKEN_CHARS)
                .contains(&input_chars);
            if !is_short_input && input_chars < SLOT_SUBJECT_MIN_TOKEN_CHARS {
                continue;
            }
            if subject_chars < SLOT_SUBJECT_MIN_TOKEN_CHARS
                || input_chars.abs_diff(subject_chars) > 2
            {
                continue;
            }

            let text_sim = levenshtein_similarity(&text_no_spaces, &subject.text_no_spaces);
            let phoneme_sim = levenshtein_similarity(&input_phonemes, &subject.phonemes);
            let min_component_similarity = if is_short_input {
                SLOT_SUBJECT_SHORT_MIN_COMPONENT_SIMILARITY
            } else {
                SLOT_SUBJECT_MIN_COMPONENT_SIMILARITY
            };
            if text_sim < min_component_similarity || phoneme_sim < min_component_similarity {
                continue;
            }

            let similarity = text_sim.max(phoneme_sim);
            match best {
                Some((_, best_similarity)) if similarity > best_similarity => {
                    runner_up = best_similarity;
                    best = Some((subject, similarity));
                }
                Some(_) => {
                    runner_up = runner_up.max(similarity);
                }
                None => {
                    best = Some((subject, similarity));
                }
            }
        }

        let (subject, similarity) = best?;
        let is_short_input = tokens[0].chars().count() <= SLOT_SUBJECT_SHORT_MAX_TOKEN_CHARS;
        let min_similarity = if is_short_input {
            SLOT_SUBJECT_SHORT_MIN_SIMILARITY
        } else {
            SLOT_SUBJECT_MIN_SIMILARITY
        };
        if similarity < min_similarity {
            return None;
        }
        let min_margin = if is_short_input {
            SLOT_SUBJECT_SHORT_MIN_MARGIN
        } else {
            SLOT_SUBJECT_MIN_MARGIN
        };
        if similarity - runner_up < min_margin {
            return None;
        }

        Some((subject, similarity))
    }

    pub(super) fn apply_slot_fuzzy_once(
        index: &CommandIndex,
        tokens: &[String],
        spans: &[(usize, usize)],
        encoder: &dyn PhoneticEncoder,
        base_confusion_count: usize,
        allow_loose_directive_context: bool,
    ) -> Vec<TokenHypothesis> {
        let mut variants = Vec::new();
        let has_directive_context = if allow_loose_directive_context {
            Self::has_any_loose_directive_slot_context(index, tokens, encoder)
        } else {
            Self::has_any_directive_slot_context(index, tokens, encoder)
        };
        if !has_directive_context {
            return variants;
        }

        for start in 0..tokens.len() {
            if Self::is_known_subject_context_token(index, &tokens[start]) {
                continue;
            }

            for pattern in index
                .slot_subject_confusion_patterns
                .starting_with(&tokens[start])
            {
                let end = start + pattern.from.len();
                if end > tokens.len() {
                    continue;
                }
                if !tokens[start..end]
                    .iter()
                    .map(String::as_str)
                    .eq(pattern.from.iter().copied())
                {
                    continue;
                }
                let has_context = if allow_loose_directive_context {
                    Self::has_any_loose_directive_slot_context(index, tokens, encoder)
                } else {
                    Self::has_directive_slot_context(index, tokens, start, end, encoder)
                };
                if !has_context {
                    continue;
                }

                let mut transformed_tokens =
                    Vec::with_capacity(tokens.len() - pattern.from.len() + pattern.to.len());
                let mut transformed_spans = Vec::with_capacity(transformed_tokens.capacity());

                transformed_tokens.extend(tokens[..start].iter().cloned());
                transformed_spans.extend(spans[..start].iter().copied());

                let replacement_span = (spans[start].0, spans[end - 1].1);
                transformed_tokens.extend(pattern.to.iter().map(|token| (*token).to_string()));
                transformed_spans.extend(std::iter::repeat_n(replacement_span, pattern.to.len()));

                transformed_tokens.extend(tokens[end..].iter().cloned());
                transformed_spans.extend(spans[end..].iter().copied());

                variants.push(TokenHypothesis {
                    tokens: transformed_tokens,
                    spans: transformed_spans,
                    confusion_count: base_confusion_count + 1,
                });
            }

            let end = start + 1;
            let Some((subject, _similarity)) =
                Self::best_subject_slot_replacement(index, &tokens[start..end], encoder)
            else {
                continue;
            };
            if subject.tokens.len() != 1 {
                continue;
            }

            let has_context = if allow_loose_directive_context {
                Self::has_any_loose_directive_slot_context(index, tokens, encoder)
            } else {
                Self::has_directive_slot_context(index, tokens, start, end, encoder)
            };
            if !has_context {
                continue;
            }

            let mut transformed_tokens = Vec::with_capacity(tokens.len());
            let mut transformed_spans = Vec::with_capacity(tokens.len());

            transformed_tokens.extend(tokens[..start].iter().cloned());
            transformed_spans.extend(spans[..start].iter().copied());

            transformed_tokens.extend(subject.tokens.iter().cloned());
            transformed_spans.push((spans[start].0, spans[start].1));

            transformed_tokens.extend(tokens[end..].iter().cloned());
            transformed_spans.extend(spans[end..].iter().copied());

            variants.push(TokenHypothesis {
                tokens: transformed_tokens,
                spans: transformed_spans,
                confusion_count: base_confusion_count + 1,
            });
        }

        variants
    }

    pub(super) fn apply_internal_noise_drop_once(
        index: &CommandIndex,
        tokens: &[String],
        spans: &[(usize, usize)],
        encoder: &dyn PhoneticEncoder,
        base_confusion_count: usize,
    ) -> Vec<TokenHypothesis> {
        if tokens.len() < 3 || tokens.len() > INTERNAL_NOISE_DROP_MAX_TOKENS {
            return Vec::new();
        }

        let mut variants = Vec::new();
        for drop_idx in 1..tokens.len() - 1 {
            if !is_stop_like_token(&tokens[drop_idx], DEFAULT_SHORT_WORD_MAX_LEN) {
                continue;
            }
            if Self::is_known_subject_context_token(index, &tokens[drop_idx - 1])
                && Self::is_known_subject_context_token(index, &tokens[drop_idx + 1])
            {
                continue;
            }

            let mut transformed_tokens = Vec::with_capacity(tokens.len() - 1);
            let mut transformed_spans = Vec::with_capacity(spans.len() - 1);
            transformed_tokens.extend(tokens[..drop_idx].iter().cloned());
            transformed_spans.extend(spans[..drop_idx].iter().copied());
            transformed_tokens.extend(tokens[drop_idx + 1..].iter().cloned());
            transformed_spans.extend(spans[drop_idx + 1..].iter().copied());

            if !Self::has_any_loose_directive_slot_context(index, &transformed_tokens, encoder)
                || !Self::has_subject_slot_context(index, &transformed_tokens, encoder)
            {
                continue;
            }

            variants.push(TokenHypothesis {
                tokens: transformed_tokens,
                spans: transformed_spans,
                confusion_count: base_confusion_count + 1,
            });
        }

        variants
    }
}
