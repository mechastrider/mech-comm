#[derive(Debug, Clone, PartialEq)]
pub struct RecognitionResult {
    pub text: String,
    pub is_final: bool,
    /// Session-local utterance correlation id, when supplied by the pipeline.
    pub utterance_id: Option<u64>,
    pub started_at_ms: u64,
    pub ended_at_ms: u64,
    pub latency_from_end_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecognizedCommand {
    pub schema_id: String,
    pub confidence: f32,
    pub source_text: String,
    /// Inclusive start / exclusive end indices into the tokenized word list used by the analyzer.
    pub word_span: Option<(usize, usize)>,
}

impl RecognizedCommand {
    pub fn new(
        schema_id: impl Into<String>,
        confidence: f32,
        source_text: impl Into<String>,
    ) -> Result<Self, RecognizedCommandError> {
        Self::new_with_word_span(schema_id, confidence, source_text, None)
    }

    pub fn new_with_word_span(
        schema_id: impl Into<String>,
        confidence: f32,
        source_text: impl Into<String>,
        word_span: Option<(usize, usize)>,
    ) -> Result<Self, RecognizedCommandError> {
        let schema_id = schema_id.into();
        if schema_id.is_empty() {
            return Err(RecognizedCommandError::EmptySchemaId);
        }
        if !(0.0..=1.0).contains(&confidence) {
            return Err(RecognizedCommandError::InvalidConfidence(confidence));
        }
        Ok(Self {
            schema_id,
            confidence,
            source_text: source_text.into(),
            word_span,
        })
    }
}

/// Result of matching a compound command tree (sequence / nested oneOf).
#[derive(Debug, Clone, PartialEq)]
pub struct CompoundRecognizedCommand {
    pub root_id: String,
    pub matched_leaves: Vec<RecognizedCommand>,
    pub total_confidence: f32,
    pub matched_words: Vec<String>,
    /// Span of consumed tokens for the whole compound match (inclusive start, exclusive end).
    pub word_span: (usize, usize),
}

impl CompoundRecognizedCommand {
    pub fn new(
        root_id: impl Into<String>,
        matched_leaves: Vec<RecognizedCommand>,
        total_confidence: f32,
        matched_words: Vec<String>,
        word_span: (usize, usize),
    ) -> Result<Self, CompoundRecognizedCommandError> {
        let root_id = root_id.into();
        if root_id.is_empty() {
            return Err(CompoundRecognizedCommandError::EmptyRootId);
        }
        if matched_leaves.is_empty() {
            return Err(CompoundRecognizedCommandError::NoMatchedLeaves);
        }
        if !(0.0..=1.0).contains(&total_confidence) {
            return Err(CompoundRecognizedCommandError::InvalidConfidence(
                total_confidence,
            ));
        }
        if word_span.0 >= word_span.1 {
            return Err(CompoundRecognizedCommandError::InvalidWordSpan);
        }
        Ok(Self {
            root_id,
            matched_leaves,
            total_confidence,
            matched_words,
            word_span,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompoundRecognizedCommandError {
    EmptyRootId,
    NoMatchedLeaves,
    InvalidConfidence(f32),
    InvalidWordSpan,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RecognizedCommandError {
    EmptySchemaId,
    InvalidConfidence(f32),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognized_command_rejects_empty_schema_id() {
        let result = RecognizedCommand::new("", 0.9, "test");
        assert!(matches!(result, Err(RecognizedCommandError::EmptySchemaId)));
    }

    #[test]
    fn recognized_command_rejects_confidence_out_of_range() {
        let result = RecognizedCommand::new("cmd", -0.1, "test");
        assert!(matches!(
            result,
            Err(RecognizedCommandError::InvalidConfidence(_))
        ));
        let result = RecognizedCommand::new("cmd", 1.1, "test");
        assert!(matches!(
            result,
            Err(RecognizedCommandError::InvalidConfidence(_))
        ));
    }

    #[test]
    fn recognized_command_accepts_valid() {
        let cmd = RecognizedCommand::new("fire", 0.95, "огонь").unwrap();
        assert_eq!(cmd.schema_id, "fire");
        assert!((cmd.confidence - 0.95).abs() < f32::EPSILON);
        assert!(cmd.word_span.is_none());
    }

    #[test]
    fn recognized_command_with_span() {
        let cmd =
            RecognizedCommand::new_with_word_span("fire", 0.95, "огонь", Some((0, 1))).unwrap();
        assert_eq!(cmd.word_span, Some((0, 1)));
    }

    #[test]
    fn recognized_command_accepts_boundary_confidence() {
        assert!(RecognizedCommand::new("cmd", 0.0, "x").is_ok());
        assert!(RecognizedCommand::new("cmd", 1.0, "x").is_ok());
    }

    #[test]
    fn compound_rejects_empty_root() {
        let leaf = RecognizedCommand::new("a", 1.0, "x").unwrap();
        let r = CompoundRecognizedCommand::new("", vec![leaf], 1.0, vec![], (0, 1));
        assert!(matches!(
            r,
            Err(CompoundRecognizedCommandError::EmptyRootId)
        ));
    }

    #[test]
    fn compound_rejects_no_leaves() {
        let r = CompoundRecognizedCommand::new("root", vec![], 1.0, vec![], (0, 1));
        assert!(matches!(
            r,
            Err(CompoundRecognizedCommandError::NoMatchedLeaves)
        ));
    }
}
