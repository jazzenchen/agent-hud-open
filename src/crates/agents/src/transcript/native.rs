//! Where the provider reads messages and what proves a pending hook is on disk.
//! Cursors refer to decoded bytes for logs and to native row positions for databases.
use serde_json::Value;
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Debug)]
pub struct Rows {
    pub lines: Vec<(u64, Value)>,
    pub next: u64,
    pub complete: bool,
    pub earlier: bool,
}
pub type ReadRows = fn(&Path, &str, Option<u64>, usize) -> Result<Rows, String>;
pub enum Source {
    Lines,
    Database(ReadRows),
}
/// One process recorded by the calling agent, before identifying the target.
pub struct Execution<'a> {
    pub id: &'a str,
    pub argv: &'a [Value],
    pub started_at_ms: Option<i64>,
    pub completed_at_ms: Option<i64>,
    pub output: Option<&'a str>,
    pub failed: bool,
}

pub struct Provider {
    /// A terminal record can be its own line or part of a whole native turn.
    pub ended: fn(&Value) -> Option<End<'_>>,
    /// Prefer process records over shell tool results when the log has both.
    pub execution: Option<fn(&Value) -> Option<Execution<'_>>>,
    pub source: Source,
    /// Called only with evidence from the same provider, session and native turn.
    pub confirms: fn(&Confirmation<'_>) -> bool,
}

pub struct End<'a> {
    /// None when the log closes its current turn by position.
    pub turn: Option<&'a str>,
    pub outcome: &'a str,
    pub at_ms: Option<i64>,
}

pub struct Confirmation<'a> {
    pub prompt: Option<&'a str>,
    pub reply: Option<&'a str>,
    pub native_prompt: Option<&'a str>,
    /// Individual user messages added to the same turn after its prompt.
    pub native_insertions: &'a [&'a str],
    pub native_replies: &'a [&'a str],
}

impl Confirmation<'_> {
    pub fn exact(&self) -> bool {
        self.prompt
            .is_none_or(|p| Some(p.trim()) == self.native_prompt.map(str::trim))
            && self.reply_matches()
    }

    pub(crate) fn reply_matches(&self) -> bool {
        self.reply.is_none_or(|text| {
            self.native_replies
                .last()
                .is_some_and(|s| s.trim() == text.trim())
        })
    }
}

pub const LINES: Provider = Provider {
    ended: |_| None,
    execution: None,
    source: Source::Lines,
    confirms: |c| c.exact(),
};

pub fn archive(path: &Path) -> bool {
    path.to_str()
        .is_some_and(|s| s.ends_with(".jsonl.zst") || s.ends_with(".jsonl.zstd"))
}

/// Open a native transcript at a decoded offset. Never advance across a short
/// decode: a writer may still be replacing the archive.
pub fn open(path: &Path, begin: u64) -> io::Result<Box<dyn Read>> {
    let mut file = File::open(path)?;
    if archive(path) {
        let mut decoder = zstd::stream::read::Decoder::new(file)?;
        decoder.window_log_max(27)?;
        if io::copy(&mut (&mut decoder).take(begin), &mut io::sink())? != begin {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        Ok(Box::new(decoder))
    } else {
        file.seek(SeekFrom::Start(begin))?;
        Ok(Box::new(file))
    }
}

pub type Stamp = (u64, Option<std::time::SystemTime>);

impl Provider {
    pub fn stamp(&self, path: &Path) -> Option<Stamp> {
        let Ok(meta) = path.metadata() else {
            return None;
        };
        let mut stamp = (meta.len(), meta.modified().ok());
        if matches!(self.source, Source::Database(_)) {
            // SQLite writes can be in WAL while the main file stays unchanged.
            let mut wal = path.as_os_str().to_os_string();
            wal.push("-wal");
            if let Ok(w) = std::fs::metadata(wal) {
                stamp.0 += w.len();
                stamp.1 = stamp.1.max(w.modified().ok());
            }
        }
        Some(stamp)
    }

    /// Visit complete native records only. The returned position can be
    /// retried after an append without consuming half a JSON value.
    pub fn visit_lines(
        &self,
        path: &Path,
        start: Option<u64>,
        from: u64,
        to: u64,
        max_line: usize,
        mut visit: impl FnMut(&Value, u64),
    ) -> Result<u64, String> {
        use std::io::{BufRead, BufReader, Read};
        let begin = start.unwrap_or(from);
        let text = open(path, begin).map_err(|e| e.to_string())?;
        let mut reader = BufReader::new(text.take(to.saturating_sub(begin)));
        let mut offset = begin;
        if start.is_none() && from > 0 {
            let mut partial = Vec::new();
            let skipped = reader
                .read_until(b'\n', &mut partial)
                .map_err(|e| e.to_string())? as u64;
            if partial.last() != Some(&b'\n') {
                return Ok(begin);
            }
            offset += skipped;
        }

        let mut line = Vec::new();
        loop {
            line.clear();
            let read = reader
                .read_until(b'\n', &mut line)
                .map_err(|e| e.to_string())? as u64;
            if read == 0 || line.last() != Some(&b'\n') {
                break;
            }
            let here = offset;
            offset += read;
            if line.len() > max_line {
                continue;
            }
            if let Ok(value) = serde_json::from_slice::<Value>(&line) {
                visit(&value, here);
            }
        }
        Ok(offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tail_inside_an_unfinished_record_does_not_advance() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("native.jsonl");
        std::fs::write(&path, b"{\"key\":").unwrap();
        let next = LINES
            .visit_lines(&path, None, 2, 7, 1024, |_, _| panic!())
            .unwrap();
        assert_eq!(next, 2);
    }
}
