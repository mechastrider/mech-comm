use std::cmp::Ordering;

use super::config::*;
use super::*;

impl PhoneticCommandAnalyzerV3 {
    pub(super) fn retrieve_top_candidates(
        index: &CommandIndex,
        variation_phonemes: &str,
        variation_word_count: usize,
        top_n: usize,
    ) -> Vec<RetrievedCandidate> {
        Self::retrieve_top_candidates_with_metrics(
            index,
            variation_phonemes,
            variation_word_count,
            top_n,
            &mut RetrievalMetrics::default(),
        )
    }

    pub(super) fn retrieve_top_candidates_with_metrics(
        index: &CommandIndex,
        variation_phonemes: &str,
        variation_word_count: usize,
        top_n: usize,
        metrics: &mut RetrievalMetrics,
    ) -> Vec<RetrievedCandidate> {
        fn retrieved_is_better(
            index: &CommandIndex,
            left: &RetrievedCandidate,
            right: &RetrievedCandidate,
        ) -> bool {
            let left_expanded = &index.expanded_phrases[left.expanded_idx];
            let right_expanded = &index.expanded_phrases[right.expanded_idx];
            left.phoneme_similarity
                .partial_cmp(&right.phoneme_similarity)
                .unwrap_or(Ordering::Equal)
                .then_with(|| {
                    left_expanded
                        .root_priority
                        .cmp(&right_expanded.root_priority)
                })
                .then_with(|| left_expanded.word_count.cmp(&right_expanded.word_count))
                .then_with(|| left_expanded.phrase_len.cmp(&right_expanded.phrase_len))
                == Ordering::Greater
        }

        metrics.calls += 1;
        let limit = top_n.max(1);
        let mut scored: Vec<RetrievedCandidate> = Vec::with_capacity(limit);
        let min_word_count = variation_word_count.saturating_sub(1);
        let max_word_count = variation_word_count + 1;
        let variation_phoneme_len = variation_phonemes.chars().count();

        for word_count in min_word_count..=max_word_count {
            let Some(expanded_indices) = index.expanded_by_word_count.get(&word_count) else {
                continue;
            };
            for &expanded_idx in expanded_indices {
                let expanded = &index.expanded_phrases[expanded_idx];
                if scored.len() == limit {
                    let worst_similarity = scored
                        .last()
                        .map(|candidate| candidate.phoneme_similarity)
                        .unwrap_or(0.0);
                    let max_possible = Self::length_similarity_upper_bound(
                        variation_phoneme_len,
                        expanded.phoneme_len,
                    );
                    if max_possible < worst_similarity {
                        metrics.length_pruned += 1;
                        continue;
                    }
                }

                metrics.candidate_comparisons += 1;
                let candidate = RetrievedCandidate {
                    expanded_idx,
                    phoneme_similarity: levenshtein_similarity(
                        variation_phonemes,
                        &expanded.phoneme_key,
                    ),
                };
                let insert_at = scored
                    .iter()
                    .position(|current| retrieved_is_better(index, &candidate, current))
                    .unwrap_or(scored.len());
                if insert_at >= limit {
                    continue;
                }
                scored.insert(insert_at, candidate);
                if scored.len() > limit {
                    scored.pop();
                }
            }
        }

        scored
    }

    pub(super) fn length_similarity_upper_bound(left_len: usize, right_len: usize) -> f32 {
        let max_len = left_len.max(right_len);
        if max_len == 0 {
            return 1.0;
        }
        let len_gap = left_len.abs_diff(right_len) as f32;
        (1.0 - len_gap / max_len as f32).clamp(0.0, 1.0)
    }

    #[cfg(test)]
    pub(super) fn retrieve_top_candidates_bruteforce(
        index: &CommandIndex,
        variation_phonemes: &str,
        variation_word_count: usize,
        top_n: usize,
    ) -> Vec<RetrievedCandidate> {
        fn retrieved_is_better(
            index: &CommandIndex,
            left: &RetrievedCandidate,
            right: &RetrievedCandidate,
        ) -> bool {
            let left_expanded = &index.expanded_phrases[left.expanded_idx];
            let right_expanded = &index.expanded_phrases[right.expanded_idx];
            left.phoneme_similarity
                .partial_cmp(&right.phoneme_similarity)
                .unwrap_or(Ordering::Equal)
                .then_with(|| {
                    left_expanded
                        .root_priority
                        .cmp(&right_expanded.root_priority)
                })
                .then_with(|| left_expanded.word_count.cmp(&right_expanded.word_count))
                .then_with(|| left_expanded.phrase_len.cmp(&right_expanded.phrase_len))
                == Ordering::Greater
        }

        let limit = top_n.max(1);
        let mut scored = Vec::with_capacity(limit);
        let min_word_count = variation_word_count.saturating_sub(1);
        let max_word_count = variation_word_count + 1;

        for word_count in min_word_count..=max_word_count {
            let Some(expanded_indices) = index.expanded_by_word_count.get(&word_count) else {
                continue;
            };
            for &expanded_idx in expanded_indices {
                let expanded = &index.expanded_phrases[expanded_idx];
                let candidate = RetrievedCandidate {
                    expanded_idx,
                    phoneme_similarity: levenshtein_similarity(
                        variation_phonemes,
                        &expanded.phoneme_key,
                    ),
                };
                let insert_at = scored
                    .iter()
                    .position(|current| retrieved_is_better(index, &candidate, current))
                    .unwrap_or(scored.len());
                if insert_at >= limit {
                    continue;
                }
                scored.insert(insert_at, candidate);
                if scored.len() > limit {
                    scored.pop();
                }
            }
        }

        scored
    }

    pub(super) fn leaf_segment_similarity(input: &PreparedPhrase, leaf: &PreparedPhrase) -> f32 {
        if input.word_count == 0 || leaf.word_count == 0 {
            return 0.0;
        }

        let text_sim = levenshtein_similarity(&input.text, &leaf.text);
        let phoneme_sim = levenshtein_similarity(&input.phonemes, &leaf.phonemes);
        text_sim.max(phoneme_sim)
    }

    pub(super) fn leaf_segment_completeness(input_len: usize, leaf_len: usize) -> f32 {
        if input_len == 0 || leaf_len == 0 {
            return 0.0;
        }

        (input_len.min(leaf_len) as f32 / leaf_len.max(1) as f32).clamp(0.0, 1.0)
    }

    pub(super) fn leaf_partition_score(
        leaf_idx: usize,
        token_idx: usize,
        input: &mut InputSegments<'_>,
        leaf_phrases: &[&PreparedPhrase],
        memo: &mut HashMap<(usize, usize), Option<LeafPartitionScore>>,
    ) -> Option<LeafPartitionScore> {
        if leaf_idx == leaf_phrases.len() {
            return (token_idx == input.len()).then_some(LeafPartitionScore {
                similarity_sum: 0.0,
                min_similarity: 1.0,
                completeness_sum: 0.0,
            });
        }

        if let Some(cached) = memo.get(&(leaf_idx, token_idx)) {
            return *cached;
        }

        let leaves_after = leaf_phrases.len() - leaf_idx - 1;
        if input.len().saturating_sub(token_idx) < leaves_after + 1 {
            memo.insert((leaf_idx, token_idx), None);
            return None;
        }

        let leaf_len = leaf_phrases[leaf_idx].word_count.max(1);
        let remaining_limit = input.len() - token_idx - leaves_after;
        let max_segment_len = remaining_limit.min(leaf_len + 2);
        let mut best: Option<LeafPartitionScore> = None;

        for segment_len in 1..=max_segment_len {
            let segment_end = token_idx + segment_len;
            let segment_similarity = Self::leaf_segment_similarity(
                input.get(token_idx, segment_end),
                leaf_phrases[leaf_idx],
            );
            let segment_completeness = Self::leaf_segment_completeness(segment_len, leaf_len);

            let Some(rest) =
                Self::leaf_partition_score(leaf_idx + 1, segment_end, input, leaf_phrases, memo)
            else {
                continue;
            };

            let candidate = LeafPartitionScore {
                similarity_sum: segment_similarity + rest.similarity_sum,
                min_similarity: segment_similarity.min(rest.min_similarity),
                completeness_sum: segment_completeness + rest.completeness_sum,
            };

            if best.is_none_or(|current| candidate.similarity_sum > current.similarity_sum) {
                best = Some(candidate);
            }
        }

        memo.insert((leaf_idx, token_idx), best);
        best
    }

    pub(super) fn compound_leaf_support(
        expanded: &ExpandedPhrase,
        input: &mut InputSegments<'_>,
    ) -> LeafSupport {
        if expanded.leaf_phrases.len() <= 1 {
            return LeafSupport {
                average_similarity: 1.0,
                min_similarity: 1.0,
                average_completeness: 1.0,
            };
        }

        if input.len() == 0 || expanded.leaf_phrases.is_empty() {
            return LeafSupport {
                average_similarity: 0.0,
                min_similarity: 0.0,
                average_completeness: 0.0,
            };
        }

        let mut memo = HashMap::new();
        let Some(partition_score) =
            Self::leaf_partition_score(0, 0, input, &expanded.leaf_phrases, &mut memo)
        else {
            return LeafSupport {
                average_similarity: 0.0,
                min_similarity: 0.0,
                average_completeness: 0.0,
            };
        };

        let leaf_count = expanded.leaf_phrases.len() as f32;
        LeafSupport {
            average_similarity: (partition_score.similarity_sum / leaf_count).clamp(0.0, 1.0),
            min_similarity: partition_score.min_similarity.clamp(0.0, 1.0),
            average_completeness: (partition_score.completeness_sum / leaf_count).clamp(0.0, 1.0),
        }
    }

    pub(super) fn score_candidate(
        variation: &Variation,
        expanded: &ExpandedPhrase,
        phoneme_sim: f32,
        encoder: &dyn PhoneticEncoder,
        input: &mut InputSegments<'_>,
    ) -> ScoreBreakdown {
        let text_sim =
            levenshtein_similarity(&variation.text_no_spaces, &expanded.phrase_no_spaces);
        let var_words = variation.segment_count.max(1);
        let cmd_words = expanded.word_count.max(1);
        let max_words = var_words.max(cmd_words) as f32;
        let len_gap = var_words.abs_diff(cmd_words) as f32;
        let len_sim = (1.0 - len_gap / max_words).clamp(0.0, 1.0);
        let leaf_support = Self::compound_leaf_support(expanded, input);
        let has_structural_parts = expanded.leaf_phrases.len() > 1;

        let mut final_score = if has_structural_parts {
            let structural_support =
                0.70 * leaf_support.average_similarity + 0.30 * leaf_support.average_completeness;
            0.50 * phoneme_sim + 0.20 * text_sim + 0.10 * len_sim + 0.20 * structural_support
        } else {
            0.60 * phoneme_sim + 0.30 * text_sim + 0.10 * len_sim
        }
        .clamp(0.0, 1.0);
        let confusion_penalty = variation.confusion_count as f32 * 0.02;
        final_score = (final_score - confusion_penalty).clamp(0.0, 1.0);
        if !has_structural_parts
            && cmd_words >= 2
            && !Self::flat_multiword_first_token_supported(variation, expanded, encoder)
        {
            final_score = 0.0;
        }
        if has_structural_parts && leaf_support.min_similarity <= 0.60 {
            final_score = final_score.min(0.69);
        }
        if expanded.leaf_ids.len() == 1
            && expanded.reject_subject_context_outside_span
            && variation.segment_count <= SHORT_SUBJECT_DIRECTIVE_MAX_WORDS
            && (text_sim < SHORT_SUBJECT_DIRECTIVE_MIN_TEXT_SIMILARITY
                || phoneme_sim < SHORT_SUBJECT_DIRECTIVE_MIN_PHONEME_SIMILARITY)
        {
            final_score = final_score.min(0.69);
        }
        if Self::is_follow_me_candidate(expanded)
            && !Self::variation_has_follow_me_evidence(&variation.text)
        {
            final_score = final_score.min(0.69);
        }
        if variation.text.split_whitespace().next() == Some("все")
            && expanded
                .leaf_ids
                .iter()
                .any(|leaf_id| leaf_id == "to_all_lance")
        {
            if expanded.phrase == "все за мной" || expanded.phrase == "все ко мне"
            {
                if variation.text != expanded.phrase {
                    final_score = final_score.min(0.69);
                }
            } else {
                final_score = final_score.min(0.69);
            }
        }

        ScoreBreakdown {
            final_score,
            phoneme_similarity: phoneme_sim,
            text_similarity: text_sim,
            length_similarity: len_sim,
            leaf_similarity: leaf_support.average_similarity,
            leaf_min_similarity: leaf_support.min_similarity,
            leaf_completeness: leaf_support.average_completeness,
            confusion_penalty,
        }
    }

    pub(super) fn is_better_candidate(
        index: &CommandIndex,
        left: &ScoredCandidate,
        right: &ScoredCandidate,
    ) -> bool {
        if Self::clean_subspan_should_prefer(left, right) {
            return true;
        }
        if Self::clean_subspan_should_prefer(right, left) {
            return false;
        }

        let left_expanded = &index.expanded_phrases[left.expanded_idx];
        let right_expanded = &index.expanded_phrases[right.expanded_idx];
        left.score
            .final_score
            .partial_cmp(&right.score.final_score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| {
                left_expanded
                    .root_priority
                    .cmp(&right_expanded.root_priority)
            })
            .then_with(|| left_expanded.word_count.cmp(&right_expanded.word_count))
            .then_with(|| left_expanded.phrase_len.cmp(&right_expanded.phrase_len))
            == Ordering::Greater
    }

    pub(super) fn clean_subspan_should_prefer(
        inner: &ScoredCandidate,
        envelope: &ScoredCandidate,
    ) -> bool {
        let inner_is_strict_subspan = envelope.original_start <= inner.original_start
            && inner.original_end <= envelope.original_end
            && (envelope.original_start < inner.original_start
                || inner.original_end < envelope.original_end);
        if !inner_is_strict_subspan {
            return false;
        }

        Self::is_clean_span_match(&inner.score) && !Self::is_clean_span_match(&envelope.score)
    }

    pub(super) fn is_clean_span_match(score: &ScoreBreakdown) -> bool {
        score.final_score >= CLEAN_SUBSPAN_MIN_FINAL_SCORE
            && score.phoneme_similarity >= CLEAN_SUBSPAN_MIN_SIMILARITY
            && score.text_similarity >= CLEAN_SUBSPAN_MIN_SIMILARITY
            && score.leaf_min_similarity >= CLEAN_SUBSPAN_MIN_SIMILARITY
    }

    pub(super) fn find_best_candidate_with_metrics(
        index: &CommandIndex,
        variations: &[Variation],
        top_n: usize,
        encoder: &dyn PhoneticEncoder,
        tokens: &[String],
        metrics: &mut RetrievalMetrics,
    ) -> Option<ScoredCandidate> {
        let mut best: Option<ScoredCandidate> = None;
        let mut retrieved_cache: HashMap<(String, usize), Vec<RetrievedCandidate>> = HashMap::new();

        for variation in variations {
            let mut input = InputSegments::new(&variation.text, encoder);
            let cache_key = (variation.phonemes.clone(), variation.segment_count);
            let retrieved = if let Some(cached) = retrieved_cache.get(&cache_key) {
                metrics.cache_hits += 1;
                cached.clone()
            } else {
                metrics.cache_misses += 1;
                let retrieved = Self::retrieve_top_candidates_with_metrics(
                    index,
                    &variation.phonemes,
                    variation.segment_count,
                    top_n,
                    metrics,
                );
                retrieved_cache.insert(cache_key, retrieved.clone());
                retrieved
            };
            for candidate in retrieved {
                let expanded = index.expanded_phrase(candidate.expanded_idx);
                let score = Self::score_candidate(
                    variation,
                    &expanded,
                    candidate.phoneme_similarity,
                    encoder,
                    &mut input,
                );
                let scored = ScoredCandidate {
                    expanded_idx: candidate.expanded_idx,
                    score,
                    original_start: variation.original_start,
                    original_end: variation.original_end,
                    variation_text: variation.text.clone(),
                };
                if Self::has_subject_context_outside_span(index, &scored, tokens) {
                    continue;
                }

                match &best {
                    Some(current) => {
                        if Self::is_better_candidate(index, &scored, current) {
                            best = Some(scored);
                        }
                    }
                    None => best = Some(scored),
                }
            }
        }

        best
    }

    pub(super) fn has_subject_context_outside_span(
        index: &CommandIndex,
        best: &ScoredCandidate,
        tokens: &[String],
    ) -> bool {
        let expanded = &index.expanded_phrases[best.expanded_idx];
        if !expanded.reject_subject_context_outside_span
            || index.subject_directive_context_tokens.is_empty()
        {
            return false;
        }

        let start = best.original_start.min(tokens.len());
        let end = best.original_end.min(tokens.len());
        if start == 0 && end >= tokens.len() {
            return false;
        }

        let mut has_outside_context = false;
        let mut outside_context_is_boundary_noise = true;

        for token in tokens[..start].iter().chain(tokens[end..].iter()) {
            if !index.subject_directive_context_tokens.contains(token)
                && !index.subject_directive_context_alias_tokens.contains(token)
            {
                continue;
            }

            has_outside_context = true;
            outside_context_is_boundary_noise &=
                is_stop_like_token(token, DEFAULT_SHORT_WORD_MAX_LEN);
        }

        if !has_outside_context {
            return false;
        }

        !(Self::is_clean_span_match(&best.score) && outside_context_is_boundary_noise)
    }

    pub(super) fn is_follow_me_candidate(expanded: &ExpandedPhrase) -> bool {
        expanded
            .leaf_ids
            .iter()
            .any(|leaf_id| leaf_id == "follow_me" || leaf_id.ends_with("_follow_me"))
    }

    fn flat_multiword_first_token_supported(
        variation: &Variation,
        expanded: &ExpandedPhrase,
        encoder: &dyn PhoneticEncoder,
    ) -> bool {
        let Some(var_first) = variation.text.split_whitespace().next() else {
            return false;
        };
        let Some(cmd_first) = expanded.phrase.split_whitespace().next() else {
            return false;
        };
        let text_sim = levenshtein_similarity(var_first, cmd_first);
        let phoneme_sim =
            levenshtein_similarity(&encoder.encode(var_first), &encoder.encode(cmd_first));
        text_sim.max(phoneme_sim) >= FLAT_MULTIWORD_FIRST_TOKEN_MIN_SIMILARITY
    }

    /// RU and EN evidence tokens coexist safely: alphabets never overlap
    /// within one utterance's tokens.
    pub(super) fn variation_has_follow_me_evidence(text: &str) -> bool {
        text.split_whitespace().any(|token| {
            matches!(
                token,
                "за" | "мной"
                    | "ко"
                    | "мне"
                    | "следуй"
                    | "следуйте"
                    | "следовать"
                    | "follow"
                    | "form"
                    | "regroup"
                    | "come"
                    | "stay"
                    | "me"
            )
        })
    }

    // Check the original utterance after ranking. Falling back to a runner-up
    // can silently change the recipient or shorten the requested directive.
    fn conflicts_with_order(
        expanded: &ExpandedPhrase,
        tokens: &[String],
        best: &ScoredCandidate,
    ) -> bool {
        let matched = &tokens[best.original_start..best.original_end];
        let Some(action) = expanded.leaf_ids.last().map(String::as_str) else {
            return false;
        };
        if action == "cancel_order"
            && matches!(
                expanded.phrase.split_whitespace().next(),
                Some("отмена" | "отбой")
            )
        {
            return !matched
                .iter()
                .any(|word| matches!(word.as_str(), "отмена" | "отбой"));
        }
        if expanded.root_id == "order"
            && tokens.windows(2).any(|pair| {
                pair[0] == "второй"
                    && matches!(pair[1].as_str(), "ленс" | "лэнс" | "ланс" | "отряд")
            })
        {
            return true;
        }
        if action == "attack" || action.ends_with("_attack_target") {
            if tokens
                .windows(3)
                .any(|words| words == ["атакуй", "по", "готовности"])
            {
                return true;
            }
            // Keep the supported «это такой» substitution unless the
            // preceding word repeats the demonstrative.
            return (matched == ["это", "такой"]
                && tokens[..best.original_start]
                    .last()
                    .is_some_and(|word| word == "это"))
                || matches!(matched, [.., a, b] if a == "так" && b == "давай");
        }
        false
    }

    pub(super) fn to_output(
        index: &CommandIndex,
        best: ScoredCandidate,
        tokens: &[String],
    ) -> AnalyzeOutput {
        let expanded = index.expanded_phrase(best.expanded_idx);
        if Self::conflicts_with_order(&expanded, tokens, &best) {
            return AnalyzeOutput {
                flat: Vec::new(),
                compound: Vec::new(),
            };
        }
        let confidence = best.score.final_score.clamp(0.0, 1.0);

        if expanded.leaf_ids.len() > 1 {
            let leaves: Vec<RecognizedCommand> = expanded
                .leaf_ids
                .iter()
                .filter_map(|leaf_id| {
                    RecognizedCommand::new_with_word_span(
                        leaf_id,
                        confidence,
                        &expanded.phrase,
                        Some((best.original_start, best.original_end)),
                    )
                    .ok()
                })
                .collect();

            let matched_words: Vec<String> = expanded
                .phrase
                .split_whitespace()
                .map(String::from)
                .collect();

            let compound = CompoundRecognizedCommand::new(
                &expanded.root_id,
                leaves,
                confidence,
                matched_words,
                (best.original_start, best.original_end),
            )
            .ok()
            .into_iter()
            .collect();

            return AnalyzeOutput {
                flat: Vec::new(),
                compound,
            };
        }

        let flat = RecognizedCommand::new_with_word_span(
            &expanded.leaf_ids[0],
            confidence,
            &expanded.phrase,
            Some((best.original_start, best.original_end)),
        )
        .ok()
        .into_iter()
        .collect();

        AnalyzeOutput {
            flat,
            compound: Vec::new(),
        }
    }

    pub(super) fn log_diagnostics(
        index: &CommandIndex,
        variations: &[Variation],
        top_n: usize,
        encoder: &dyn PhoneticEncoder,
    ) {
        let mut scored = Vec::new();

        for variation in variations {
            let mut input = InputSegments::new(&variation.text, encoder);
            for candidate in Self::retrieve_top_candidates(
                index,
                &variation.phonemes,
                variation.segment_count,
                top_n,
            ) {
                let expanded = index.expanded_phrase(candidate.expanded_idx);
                let score = Self::score_candidate(
                    variation,
                    &expanded,
                    candidate.phoneme_similarity,
                    encoder,
                    &mut input,
                );
                scored.push(ScoredCandidate {
                    expanded_idx: candidate.expanded_idx,
                    score,
                    original_start: variation.original_start,
                    original_end: variation.original_end,
                    variation_text: variation.text.clone(),
                });
            }
        }

        scored.sort_by(|a, b| {
            b.score
                .final_score
                .partial_cmp(&a.score.final_score)
                .unwrap_or(Ordering::Equal)
        });

        for candidate in scored.into_iter().take(12) {
            let expanded = index.expanded_phrase(candidate.expanded_idx);
            tracing::info!(
                root = %expanded.root_id,
                leaves = ?expanded.leaf_ids,
                phrase = %expanded.phrase,
                variation = %candidate.variation_text,
                final_score = candidate.score.final_score,
                phoneme_similarity = candidate.score.phoneme_similarity,
                text_similarity = candidate.score.text_similarity,
                length_similarity = candidate.score.length_similarity,
                leaf_similarity = candidate.score.leaf_similarity,
                leaf_min_similarity = candidate.score.leaf_min_similarity,
                leaf_completeness = candidate.score.leaf_completeness,
                confusion_penalty = candidate.score.confusion_penalty,
                span_start = candidate.original_start,
                span_end = candidate.original_end,
                "analyzer v3 candidate"
            );
            eprintln!(
                "analyzer v3 candidate: root={} leaves={:?} phrase={:?} variation={:?} score={:.3} phoneme={:.3} text={:.3} len={:.3} leaf={:.3} leaf_min={:.3} leaf_complete={:.3} confusion_penalty={:.3} span={}..{}",
                expanded.root_id,
                expanded.leaf_ids,
                expanded.phrase,
                candidate.variation_text,
                candidate.score.final_score,
                candidate.score.phoneme_similarity,
                candidate.score.text_similarity,
                candidate.score.length_similarity,
                candidate.score.leaf_similarity,
                candidate.score.leaf_min_similarity,
                candidate.score.leaf_completeness,
                candidate.score.confusion_penalty,
                candidate.original_start,
                candidate.original_end,
            );
        }
    }
}
