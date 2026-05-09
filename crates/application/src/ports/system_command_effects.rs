/// Side effects for `CommandAction::SystemAction` (voice input toggle, stop listening, etc.).
pub trait SystemCommandEffects: Send + Sync {
    /// Returns `true` if the action was recognized and handled.
    fn dispatch(&self, action_name: &str) -> bool;
}

/// No-op handler for tests and minimal wiring.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoopSystemCommandEffects;

impl SystemCommandEffects for NoopSystemCommandEffects {
    fn dispatch(&self, _action_name: &str) -> bool {
        true
    }
}
