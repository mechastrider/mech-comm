#[derive(Debug, Clone, PartialEq)]
pub struct RecognitionResult {
    pub text: String,
    pub is_final: bool,
    pub started_at_ms: u64,
    pub ended_at_ms: u64,
    pub latency_from_end_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecognizedCommand {
    pub schema_id: String,
    pub confidence: f32,
    pub source_text: String,
}

impl RecognizedCommand {
    pub fn new(
        schema_id: impl Into<String>,
        confidence: f32,
        source_text: impl Into<String>,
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
        })
    }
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
    }

    #[test]
    fn recognized_command_accepts_boundary_confidence() {
        assert!(RecognizedCommand::new("cmd", 0.0, "x").is_ok());
        assert!(RecognizedCommand::new("cmd", 1.0, "x").is_ok());
    }
}
