
/// Staged measurement entry only (`stage.sh`): the direct attempt at any width.
#[doc(hidden)]
pub fn staged_attempt(data: &[u8], workers: usize) -> Option<(Vec<u8>, usize)> {
    attempt_budget(data, workers, MAX_OUTPUT)
}
