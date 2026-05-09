#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadResult {
    Silence,
    SpeechStart,
    Speech,
    SpeechEnd,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vad_result_variants() {
        assert_ne!(VadResult::Silence, VadResult::SpeechStart);
        assert_ne!(VadResult::Speech, VadResult::SpeechEnd);
    }
}
