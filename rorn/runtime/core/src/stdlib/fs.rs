use std::fs::{self, OpenOptions};
#[cfg(unix)]
use std::fs::File;
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn normalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    let path = path.as_ref();
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => result.push(prefix.as_os_str()),
            Component::RootDir => result.push(component.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if result.file_name().is_some() {
                    result.pop();
                } else if result.is_absolute() {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "path traverses above its root",
                    ));
                } else {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "relative path traverses above its starting directory",
                    ));
                }
            }
            Component::Normal(name) => result.push(name),
        }
    }
    if result.as_os_str().is_empty() {
        result.push(".");
    }
    Ok(result)
}

pub fn join(base: impl AsRef<Path>, child: impl AsRef<Path>) -> io::Result<PathBuf> {
    normalize(base.as_ref().join(child))
}

pub fn read_bytes(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    fs::read(path)
}

pub fn read_text(path: impl AsRef<Path>) -> io::Result<String> {
    let bytes = read_bytes(path)?;
    String::from_utf8(bytes)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.utf8_error()))
}

pub fn write_bytes(path: impl AsRef<Path>, bytes: &[u8]) -> io::Result<()> {
    fs::write(path, bytes)
}

pub fn write_text(path: impl AsRef<Path>, text: &str) -> io::Result<()> {
    write_bytes(path, text.as_bytes())
}

pub fn write_atomic(path: impl AsRef<Path>, bytes: &[u8]) -> io::Result<()> {
    let path = path.as_ref();
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "atomic write destination must name a file",
        )
    })?;

    let (temp_path, mut file) = loop {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let mut candidate = parent.to_path_buf();
        candidate.push(format!(
            ".{}.{}.{}.tmp",
            file_name.to_string_lossy(),
            std::process::id(),
            sequence
        ));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => break (candidate, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };

    let write_result: io::Result<()> = (|| {
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, path)?;
        #[cfg(unix)]
        File::open(parent)?.sync_all()?;
        Ok(())
    })();

    if let Err(error) = write_result {
        if temp_path.exists() {
            if let Err(cleanup_error) = fs::remove_file(&temp_path) {
                return Err(io::Error::new(
                    error.kind(),
                    format!(
                        "{}; additionally failed to remove temporary file '{}': {}",
                        error,
                        temp_path.display(),
                        cleanup_error
                    ),
                ));
            }
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{join, normalize, read_bytes, read_text, write_atomic, write_text};
    use std::fs;
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_directory() -> std::path::PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "rorn-stdlib-fs-{}-{}",
            std::process::id(),
            nonce
        ));
        fs::create_dir(&path).expect("create isolated test directory");
        path
    }

    #[test]
    fn lexical_paths_cannot_escape_relative_root() {
        assert_eq!(
            normalize("a/./b/../c").expect("normalize"),
            Path::new("a/c")
        );
        assert_eq!(join("a/b", "../c").expect("join"), Path::new("a/c"));
        assert!(normalize("../outside").is_err());
    }

    #[test]
    fn atomic_write_replaces_complete_file_contents() {
        let directory = test_directory();
        let path = directory.join("state.txt");
        write_text(&path, "old").expect("initial write");
        write_atomic(&path, b"new contents").expect("atomic replace");
        assert_eq!(read_text(&path).expect("read text"), "new contents");
        assert_eq!(read_bytes(&path).expect("read bytes"), b"new contents");
        fs::remove_file(path).expect("remove test file");
        fs::remove_dir(directory).expect("remove test directory");
    }
}