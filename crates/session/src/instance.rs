//! Only one session at a time for a user (POL-09).
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// Held while the session exists. The file is empty: it only marks the place.
#[derive(Debug)]
pub struct InstanceGuard {
    file: Option<File>,
    path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    AlreadyRunning,
    Unavailable,
}

impl InstanceGuard {
    /// In the temporary folder, which on Windows belongs to the user.
    pub fn acquire() -> Result<Self, InstanceError> {
        Self::acquire_at(&std::env::temp_dir().join("opensource-skydrive-session.lock"))
    }

    pub fn acquire_at(path: &Path) -> Result<Self, InstanceError> {
        match open_exclusive(path) {
            Ok(file) => Ok(Self { file: Some(file), path: path.into() }),
            Err(error) if is_taken(&error) => Err(InstanceError::AlreadyRunning),
            Err(_) => Err(InstanceError::Unavailable),
        }
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        self.file.take();
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Windows refuses a second handle while this one is open and closes it if the
/// process dies, so a crash leaves nothing locked.
#[cfg(windows)]
fn open_exclusive(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(path)
}

#[cfg(windows)]
fn is_taken(error: &io::Error) -> bool {
    // ERROR_SHARING_VIOLATION, and ERROR_ACCESS_DENIED while the file is being removed.
    matches!(error.raw_os_error(), Some(32 | 5))
}

/// Elsewhere only the simulator runs. After a crash the file stays, and the next
/// session is refused until someone removes it.
#[cfg(not(windows))]
fn open_exclusive(path: &Path) -> io::Result<File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

#[cfg(not(windows))]
fn is_taken(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::AlreadyExists
}
