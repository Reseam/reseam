// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::sync::Arc;

/// Reads and writes at an explicit offset, so one descriptor can be used from
/// several threads at once and a writer never has to track where the cursor
/// is. Callers must not rely on the cursor afterwards: Windows moves it.
pub trait FileExt {
    fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;
    fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize>;

    fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
        while !buf.is_empty() {
            match self.read_at(buf, offset) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => {
                    buf = &mut buf[n..];
                    offset += n as u64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    fn write_all_at(&self, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
        while !buf.is_empty() {
            match self.write_at(buf, offset) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    buf = &buf[n..];
                    offset += n as u64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

#[cfg(unix)]
impl FileExt for File {
    fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        std::os::unix::fs::FileExt::read_at(self, buf, offset)
    }

    fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
        std::os::unix::fs::FileExt::write_at(self, buf, offset)
    }
}

#[cfg(windows)]
impl FileExt for File {
    fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        std::os::windows::fs::FileExt::seek_read(self, buf, offset)
    }

    fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
        std::os::windows::fs::FileExt::seek_write(self, buf, offset)
    }
}

#[cfg(target_os = "wasi")]
impl FileExt for File {
    fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        let mut file = self;
        file.seek(SeekFrom::Start(offset))?;
        file.read(buf)
    }

    fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
        let mut file = self;
        file.seek(SeekFrom::Start(offset))?;
        io::Write::write(&mut file, buf)
    }
}

/// A positional file reader: clones share the descriptor but keep their own
/// offset.
#[derive(Clone)]
pub struct FileReader {
    file: Arc<File>,
    /// Where this reader's bytes start in the file.
    start: u64,
    pos: u64,
    len: u64,
}

impl FileReader {
    /// Creates an independent positional cursor over an open file, which other
    /// holders of the `Arc` may share. Clones share the file descriptor and
    /// retain their own seek position. End-relative seeks use the length
    /// observed here; the source must remain unchanged.
    pub fn new(file: impl Into<Arc<File>>) -> io::Result<Self> {
        let file = file.into();
        let len = file.metadata()?.len();
        Ok(Self {
            file,
            start: 0,
            pos: 0,
            len,
        })
    }

    /// A reader of `range` of this one's bytes, such as a file stored in an
    /// archive, with offsets counted from the start of the range.
    #[must_use]
    pub fn slice(&self, range: Range<u64>) -> Self {
        Self {
            file: Arc::clone(&self.file),
            start: self.start + range.start,
            pos: 0,
            len: range.end - range.start,
        }
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    /// Where this reader's bytes are in [`Self::file`].
    pub fn range(&self) -> Range<u64> {
        self.start..self.start + self.len
    }
}

impl Read for FileReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let rest = self.len.saturating_sub(self.pos).min(buf.len() as u64) as usize;
        let n = self.file.read_at(&mut buf[..rest], self.start + self.pos)?;
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for FileReader {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let (base, delta) = match pos {
            SeekFrom::Start(offset) => (offset, 0),
            SeekFrom::End(delta) => (self.len, delta),
            SeekFrom::Current(delta) => (self.pos, delta),
        };
        self.pos = base
            .checked_add_signed(delta)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "seek before start"))?;
        Ok(self.pos)
    }
}

/// The host-mounted temporary directory. WASI does not implement `env::temp_dir`.
pub fn temp_root() -> std::path::PathBuf {
    #[cfg(target_os = "wasi")]
    {
        std::path::PathBuf::from("/tmp")
    }
    #[cfg(not(target_os = "wasi"))]
    {
        std::env::temp_dir()
    }
}

/// Where files worth keeping between runs go: `reseam` in the user's cache
/// directory. An Android host points `TMPDIR` at its own cache directory, the
/// one place it may write, and a WASI host mounts its scratch directory.
pub fn cache_root() -> std::path::PathBuf {
    #[cfg(any(target_os = "android", target_os = "wasi"))]
    let root = temp_root();
    #[cfg(windows)]
    let root = std::env::var_os("LOCALAPPDATA").map_or_else(temp_root, std::path::PathBuf::from);
    #[cfg(not(any(target_os = "android", target_os = "wasi", windows)))]
    let root = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".cache"))
        })
        .unwrap_or_else(temp_root);
    root.join("reseam")
}

/// Creates an unlinked temporary file under the host's scratch directory.
pub fn temporary_file() -> io::Result<File> {
    #[cfg(target_os = "wasi")]
    {
        tempfile::tempfile_in(temp_root())
    }
    #[cfg(not(target_os = "wasi"))]
    {
        tempfile::tempfile()
    }
}
