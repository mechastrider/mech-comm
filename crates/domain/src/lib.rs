//! Domain layer: entities, value objects, and error types.

pub mod entities;
pub mod errors;

pub use entities::audio::{AudioCaptureMetrics, AudioChunk, AudioDevice};
pub use entities::command::{
    CommandAction, CommandActionError, CommandDisplayMetadata, CommandNode, CommandNodeError,
    CommandSchema, CommandSchemaError, SubjectDirectiveDirective, SubjectDirectiveSubject,
};
pub use entities::recognition_result::{
    CompoundRecognizedCommand, CompoundRecognizedCommandError, RecognitionResult,
    RecognizedCommand, RecognizedCommandError,
};
pub use entities::vad::VadResult;
pub use errors::{AppError, AppResult};
