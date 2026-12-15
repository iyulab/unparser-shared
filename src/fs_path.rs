//! File-system errors that name the path they failed on.
//!
//! A bare [`io::Error`] carries only the operating system's text ("No such file or directory"),
//! so a caller that hands in several paths -- an input file and an output folder, or a batch
//! of inputs -- cannot tell which one failed. [`named`] wraps the error with what was being done
//! and to which path; the [`io::ErrorKind`] is kept, and the operating system's error stays
//! reachable as the [`source`](std::error::Error::source).
//!
//! The functions below are the `std::fs` calls a converter's command-line tool makes for its
//! output, each naming its path on failure.

use std::fmt;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

/// What an I/O failure was doing and to which path: the message of the [`io::Error`] that
/// [`named`] builds. Its source is the original error.
#[derive(Debug)]
struct PathError {
    action: &'static str,
    path: PathBuf,
    source: io::Error,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "cannot {} '{}': {}",
            self.action,
            self.path.display(),
            self.source
        )
    }
}

impl std::error::Error for PathError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// `source`, which happened while doing `action` ("read", "write output file") to `path`,
/// as an error whose message names both: `cannot <action> '<path>': <source>`. The kind is
/// `source`'s, and `source` is its source.
pub fn named(action: &'static str, path: &Path, source: io::Error) -> io::Error {
    io::Error::new(
        source.kind(),
        PathError {
            action,
            path: path.to_path_buf(),
            source,
        },
    )
}

/// [`fs::create_dir_all`], naming the directory on failure.
pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    let path = path.as_ref();
    fs::create_dir_all(path).map_err(|e| named("create output directory", path, e))
}

/// [`fs::write`], naming the file on failure.
pub fn write(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let path = path.as_ref();
    fs::write(path, contents).map_err(|e| named("write output file", path, e))
}

/// [`File::create`], naming the file on failure.
pub fn create(path: impl AsRef<Path>) -> io::Result<File> {
    let path = path.as_ref();
    File::create(path).map_err(|e| named("create output file", path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "unparser-shared-fs-path-{}-{name}",
            std::process::id()
        ))
    }

    #[test]
    fn a_named_error_keeps_the_kind_and_the_source() {
        let source = io::Error::new(io::ErrorKind::NotFound, "gone");
        let err = named("read", Path::new("in.pdf"), source);
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        assert_eq!(err.to_string(), "cannot read 'in.pdf': gone");
        let inner = err.get_ref().and_then(|e| e.source()).expect("a source");
        assert_eq!(inner.to_string(), "gone");
    }

    #[test]
    fn a_failure_names_the_path_and_the_role() {
        // A file where a directory is needed: nothing can be created below it.
        let blocker = scratch("blocker");
        fs::write(&blocker, b"x").unwrap();
        let below = blocker.join("out");

        let dir_err = create_dir_all(&below).unwrap_err();
        let write_err = write(below.join("a.md"), b"x").unwrap_err();
        let file_err = create(below.join("b.md")).unwrap_err();
        let _ = fs::remove_file(&blocker);

        let shown = below.display().to_string();
        for (err, role) in [
            (dir_err, "create output directory"),
            (write_err, "write output file"),
            (file_err, "create output file"),
        ] {
            let message = err.to_string();
            assert!(
                message.starts_with(&format!("cannot {role} '")),
                "{message}"
            );
            assert!(message.contains(&shown), "{message}");
            assert!(
                err.get_ref().and_then(|e| e.source()).is_some(),
                "{message}"
            );
        }
    }

    #[test]
    fn success_is_untouched() {
        let dir = scratch("ok");
        create_dir_all(&dir).unwrap();
        write(dir.join("a.md"), b"hello").unwrap();
        drop(create(dir.join("b.md")).unwrap());
        assert_eq!(fs::read(dir.join("a.md")).unwrap(), b"hello");
        let _ = fs::remove_dir_all(&dir);
    }
}
