//! A seekable WAV output for a browser that keeps the render in memory.

use std::io::{self, Cursor, Seek, SeekFrom, Write};

pub(super) const MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Default)]
pub(super) struct BrowserBounce(Cursor<Vec<u8>>);

impl BrowserBounce {
    pub(super) fn into_bytes(self) -> Vec<u8> {
        self.0.into_inner()
    }
}

impl Write for BrowserBounce {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let end = self.0.position().saturating_add(bytes.len() as u64);
        if end > MAX_BYTES as u64 {
            return Err(io::Error::new(io::ErrorKind::FileTooLarge, "Browser WAV exports are limited to 64 MiB."));
        }
        let buffer = self.0.get_mut();
        let end = end as usize;
        if end > buffer.capacity() {
            let capacity = end.max(buffer.capacity().saturating_mul(2)).min(MAX_BYTES);
            buffer.try_reserve_exact(capacity - buffer.len()).map_err(|_| io::ErrorKind::OutOfMemory)?;
        }
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for BrowserBounce {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.0.seek(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_bounce_header_rewrite_and_size_limit() {
        let mut out = BrowserBounce::default();
        out.write_all(b"header samples").unwrap();
        out.seek(SeekFrom::Start(0)).unwrap();
        out.write_all(b"frames").unwrap();
        out.seek(SeekFrom::Start(MAX_BYTES as u64)).unwrap();
        assert_eq!(out.write(b"x").unwrap_err().kind(), io::ErrorKind::FileTooLarge);
        assert_eq!(out.into_bytes(), b"frames samples");
    }
}
