use crate::dto::DiagnosticEvent;

/// Non-blocking telemetry boundary used by the real-time pipeline.
pub trait RuntimeDiagnostics: Send + Sync {
    fn is_enabled(&self) -> bool {
        false
    }

    fn try_record(&self, event: DiagnosticEvent);
}

#[derive(Debug, Default)]
pub struct NoopRuntimeDiagnostics;

impl RuntimeDiagnostics for NoopRuntimeDiagnostics {
    fn try_record(&self, _event: DiagnosticEvent) {}
}
