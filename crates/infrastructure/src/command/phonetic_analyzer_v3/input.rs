use super::config::*;
use super::*;

impl PhoneticCommandAnalyzerV3 {
    pub(super) fn normalize_source_text(text: &str) -> String {
        text.to_lowercase()
            .chars()
            .map(|c| match c {
                'ё' => 'е',
                c if c.is_alphanumeric() => c,
                _ => ' ',
            })
            .collect::<String>()
    }

    pub(super) fn tokenize(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    pub(super) fn significant_word_count(tokens: &[String], short_word_max_len: usize) -> usize {
        tokens
            .iter()
            .filter(|token| !is_stop_like_token(token, short_word_max_len))
            .count()
    }

    pub(super) fn generate_ngrams(
        words: &[String],
        original_spans: &[(usize, usize)],
        max_n: usize,
    ) -> Vec<Ngram> {
        let num_words = words.len();
        let mut ngrams = Vec::new();
        for n in (1..=max_n.min(num_words)).rev() {
            for i in 0..=num_words - n {
                ngrams.push(Ngram {
                    tokens: words[i..i + n].to_vec(),
                    start_token: i,
                    end_token: i + n,
                    original_start: original_spans[i].0,
                    original_end: original_spans[i + n - 1].1,
                });
            }
        }
        ngrams
    }

    pub(super) fn build_variation(
        segments: Vec<String>,
        encoder: &dyn PhoneticEncoder,
        original_start: usize,
        original_end: usize,
        confusion_count: usize,
    ) -> Variation {
        let text = segments.join(" ");
        let text_no_spaces = segments.join("");
        let phonemes = encoder.encode(&text_no_spaces);
        Variation {
            text,
            text_no_spaces,
            phonemes,
            segment_count: segments.len(),
            original_start,
            original_end,
            confusion_count,
        }
    }

    pub(super) fn enumerate_segment_variants(
        tokens: &[String],
        short_word_max_len: usize,
        cursor: usize,
        remaining_segments: usize,
        current_segments: &mut Vec<String>,
        out: &mut Vec<(Vec<String>, usize)>,
    ) {
        if remaining_segments == 0 {
            out.push((current_segments.clone(), cursor));
            return;
        }
        if cursor >= tokens.len() {
            return;
        }

        let min_tokens_needed = remaining_segments;
        if tokens.len() - cursor < min_tokens_needed {
            return;
        }

        current_segments.push(tokens[cursor].clone());
        Self::enumerate_segment_variants(
            tokens,
            short_word_max_len,
            cursor + 1,
            remaining_segments - 1,
            current_segments,
            out,
        );
        current_segments.pop();

        if tokens[cursor].chars().count() > short_word_max_len {
            return;
        }

        let mut short_run_end = cursor;
        while short_run_end < tokens.len()
            && tokens[short_run_end].chars().count() <= short_word_max_len
        {
            short_run_end += 1;
        }
        let short_run_len = short_run_end - cursor;
        if short_run_len < 2 {
            return;
        }

        let max_capture_by_segments = tokens.len() - cursor - (remaining_segments - 1);
        let max_capture = short_run_len.min(max_capture_by_segments);
        let mut merged_char_count = tokens[cursor].chars().count();
        for capture_len in 2..=max_capture {
            merged_char_count += tokens[cursor + capture_len - 1].chars().count();
            if merged_char_count > DEFAULT_MAX_MERGED_CHARS {
                break;
            }
            let merged = tokens[cursor..cursor + capture_len].join("");
            current_segments.push(merged);
            Self::enumerate_segment_variants(
                tokens,
                short_word_max_len,
                cursor + capture_len,
                remaining_segments - 1,
                current_segments,
                out,
            );
            current_segments.pop();
        }
    }

    pub(super) fn generate_variations_for_ngram(
        tokens: &[String],
        original_spans: &[(usize, usize)],
        ngram: &Ngram,
        short_word_max_len: usize,
        encoder: &dyn PhoneticEncoder,
        confusion_count: usize,
    ) -> Vec<Variation> {
        let target_segments = ngram.tokens.len();
        let mut raw_variants = Vec::new();
        let mut current_segments = Vec::with_capacity(target_segments);
        Self::enumerate_segment_variants(
            tokens,
            short_word_max_len,
            ngram.start_token,
            target_segments,
            &mut current_segments,
            &mut raw_variants,
        );

        let mut result = Vec::new();
        let mut seen = HashSet::new();
        for (segments, consumed_end) in raw_variants {
            if consumed_end < ngram.end_token {
                continue;
            }
            let key = format!("{}|{}", segments.join("|"), consumed_end);
            if !seen.insert(key) {
                continue;
            }
            let original_end = if consumed_end == ngram.end_token {
                ngram.original_end
            } else {
                original_spans[consumed_end - 1].1
            };
            let variation = Self::build_variation(
                segments,
                encoder,
                ngram.original_start,
                original_end,
                confusion_count,
            );
            result.push(variation);
        }

        result
    }

    pub(super) fn apply_confusion_once(
        index: &CommandIndex,
        tokens: &[String],
        original_spans: &[(usize, usize)],
        base_confusion_count: usize,
    ) -> Vec<TokenHypothesis> {
        let mut variants = Vec::new();

        for start in 0..tokens.len() {
            for pattern in index.confusion_patterns.starting_with(&tokens[start]) {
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

                let mut transformed_tokens =
                    Vec::with_capacity(tokens.len() - pattern.from.len() + pattern.to.len());
                let mut transformed_spans = Vec::with_capacity(transformed_tokens.capacity());

                transformed_tokens.extend(tokens[..start].iter().cloned());
                transformed_spans.extend(original_spans[..start].iter().copied());

                let replacement_span = (original_spans[start].0, original_spans[end - 1].1);
                transformed_tokens.extend(pattern.to.iter().map(|token| (*token).to_string()));
                transformed_spans.extend(std::iter::repeat_n(replacement_span, pattern.to.len()));

                transformed_tokens.extend(tokens[end..].iter().cloned());
                transformed_spans.extend(original_spans[end..].iter().copied());

                variants.push(TokenHypothesis {
                    tokens: transformed_tokens,
                    spans: transformed_spans,
                    confusion_count: base_confusion_count + 1,
                });
            }
        }

        variants
    }
    pub(super) fn generate_token_normalization_variants(
        index: &CommandIndex,
        tokens: &[String],
        original_spans: &[(usize, usize)],
        encoder: &dyn PhoneticEncoder,
    ) -> Vec<TokenHypothesis> {
        fn push_unique(
            variants: &mut Vec<TokenHypothesis>,
            seen: &mut HashSet<String>,
            hypothesis: TokenHypothesis,
        ) -> Option<TokenHypothesis> {
            let key = hypothesis.tokens.join("\u{1f}");
            if !seen.insert(key) {
                return None;
            }
            variants.push(hypothesis.clone());
            Some(hypothesis)
        }

        let mut variants = Vec::new();
        let mut seen = HashSet::new();

        for first in Self::apply_confusion_once(index, tokens, original_spans, 0) {
            let Some(first) = push_unique(&mut variants, &mut seen, first) else {
                continue;
            };

            for second in Self::apply_confusion_once(
                index,
                &first.tokens,
                &first.spans,
                first.confusion_count,
            ) {
                push_unique(&mut variants, &mut seen, second);
            }

            for slot in Self::apply_slot_fuzzy_once(
                index,
                &first.tokens,
                &first.spans,
                encoder,
                first.confusion_count,
                false,
            ) {
                push_unique(&mut variants, &mut seen, slot);
            }
        }

        for slot in Self::apply_slot_fuzzy_once(index, tokens, original_spans, encoder, 0, false) {
            push_unique(&mut variants, &mut seen, slot);
        }

        for noise_drop in
            Self::apply_internal_noise_drop_once(index, tokens, original_spans, encoder, 0)
        {
            let Some(noise_drop) = push_unique(&mut variants, &mut seen, noise_drop) else {
                continue;
            };

            for slot in Self::apply_slot_fuzzy_once(
                index,
                &noise_drop.tokens,
                &noise_drop.spans,
                encoder,
                noise_drop.confusion_count,
                true,
            ) {
                push_unique(&mut variants, &mut seen, slot);
            }
        }

        variants
    }

    pub(super) fn generate_input_variations_with_stats(
        index: &CommandIndex,
        tokens: &[String],
        original_spans: &[(usize, usize)],
        max_n: usize,
        short_word_max_len: usize,
        encoder: &dyn PhoneticEncoder,
    ) -> InputGenerationOutput {
        fn push_unique_variations(
            variations: &mut Vec<Variation>,
            seen: &mut HashSet<VariationKey>,
            stats: &mut InputGenerationStats,
            new_variations: Vec<Variation>,
        ) {
            for variation in new_variations {
                if seen.insert(VariationKey::from(&variation)) {
                    variations.push(variation);
                } else {
                    stats.duplicate_variations += 1;
                }
            }
        }

        let ngrams = Self::generate_ngrams(tokens, original_spans, max_n);
        let mut variations = Vec::new();
        let mut seen_variations = HashSet::new();
        let mut stats = InputGenerationStats::default();
        for ngram in &ngrams {
            push_unique_variations(
                &mut variations,
                &mut seen_variations,
                &mut stats,
                Self::generate_variations_for_ngram(
                    tokens,
                    original_spans,
                    ngram,
                    short_word_max_len,
                    encoder,
                    0,
                ),
            );
        }

        let token_hypotheses =
            Self::generate_token_normalization_variants(index, tokens, original_spans, encoder);
        stats.normalization_variants = token_hypotheses.len();

        let mut seen_hypotheses = HashSet::new();
        for hypothesis in token_hypotheses {
            let hypothesis_key = hypothesis.tokens.join("\u{1f}");
            if !seen_hypotheses.insert(hypothesis_key) {
                continue;
            }
            let ngrams = Self::generate_ngrams(&hypothesis.tokens, &hypothesis.spans, max_n);
            for ngram in &ngrams {
                push_unique_variations(
                    &mut variations,
                    &mut seen_variations,
                    &mut stats,
                    Self::generate_variations_for_ngram(
                        &hypothesis.tokens,
                        &hypothesis.spans,
                        ngram,
                        short_word_max_len,
                        encoder,
                        hypothesis.confusion_count,
                    ),
                );
            }
        }
        stats.final_variations = variations.len();
        InputGenerationOutput { variations, stats }
    }
}
