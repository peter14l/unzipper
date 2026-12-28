use std::io;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

#[derive(Debug, Clone)]
pub struct ExtractionResult {
    pub archive: PathBuf,
    pub destination: PathBuf,
    pub status: ExtractionStatus,
    pub timestamp: String,
    pub file_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtractionStatus {
    Started,
    Completed,
    Failed(String),
}

#[derive(Debug)]
pub enum ExtractError {
    Open(io::Error),
    Read(zip::result::ZipError),
    CreateDir(io::Error),
    Write(io::Error),
    InvalidPath(String),
}

impl std::fmt::Display for ExtractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExtractError::Open(e) => write!(f, "failed to open archive: {e}"),
            ExtractError::Read(e) => write!(f, "failed to read archive: {e}"),
            ExtractError::CreateDir(e) => write!(f, "failed to create destination: {e}"),
            ExtractError::Write(e) => write!(f, "failed to write file: {e}"),
            ExtractError::InvalidPath(p) => write!(f, "invalid path in archive: {p}"),
        }
    }
}

impl std::error::Error for ExtractError {}

pub struct Extractor;

impl Extractor {
    pub fn extract<P: AsRef<Path>>(&self, archive: P) -> Result<ExtractionResult, ExtractError> {
        let archive_path = archive.as_ref().to_path_buf();
        let file = std::fs::File::open(&archive_path).map_err(ExtractError::Open)?;
        let mut zip = ZipArchive::new(file).map_err(ExtractError::Read)?;

        let stem = archive_path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or_else(|| ExtractError::InvalidPath("no file stem".to_string()))?;
        let parent = archive_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let destination = parent.join(stem);

        std::fs::create_dir_all(&destination).map_err(ExtractError::CreateDir)?;

        let mut file_count = 0usize;

        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(ExtractError::Read)?;
            let entry_path = entry.enclosed_name().ok_or_else(|| {
                ExtractError::InvalidPath(format!("entry {i}: invalid path"))
            })?;

            let target = destination.join(entry_path);

            if entry.is_dir() {
                std::fs::create_dir_all(&target).map_err(ExtractError::CreateDir)?;
            } else {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(ExtractError::CreateDir)?;
                }
                let mut out = std::fs::File::create(&target).map_err(ExtractError::Write)?;
                std::io::copy(&mut entry, &mut out).map_err(ExtractError::Write)?;
            }
            file_count += 1;
        }

        Ok(ExtractionResult {
            archive: archive_path,
            destination,
            status: ExtractionStatus::Completed,
            timestamp: time_now(),
            file_count,
        })
    }
}

fn time_now() -> String {
    use std::fmt::Write;
    let now = std::time::SystemTime::now();
    let datetime: chrono::DateTime<chrono::Local> = now.into();
    let mut s = String::new();
    let _ = write!(s, "{}", datetime.format("%H:%M:%S"));
    s
}
