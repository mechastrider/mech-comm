use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use mech_comm_domain::AppResult;

use crate::dto::ModelDownloadSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelDownloadPhase {
    Connecting,
    Downloading,
    Extracting,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelDownloadProgress {
    pub phase: ModelDownloadPhase,
    pub received: u64,
    pub total: Option<u64>,
}

pub type ProgressCallback = Box<dyn Fn(ModelDownloadProgress) + Send>;

/// Downloads and installs a model under the models dir; returns the
/// installed path. Implementations must honour `cancel` promptly and
/// clean up partial files on cancellation or failure.
pub trait ModelDownloader: Send + Sync {
    fn download(
        &self,
        spec: &ModelDownloadSpec,
        models_dir: &Path,
        on_progress: ProgressCallback,
        cancel: Arc<AtomicBool>,
    ) -> AppResult<PathBuf>;
}
