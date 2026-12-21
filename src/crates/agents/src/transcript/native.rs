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
pub struct Provider {
    pub source: Source,
    /// Called only with evidence from the same provider, session and native turn.
    pub confirms: fn(&Confirmation<'_>) -> bool,
}

pub struct Confirmation<'a> {
    pub prompt: Option<&'a str>,
    pub reply: Option<&'a str>,
    pub native_prompt: Option<&'a str>,
    pub native_replies: &'a [&'a str],
}

impl Confirmation<'_> {
    pub fn exact(&self) -> bool {
        self.prompt
            .is_none_or(|p| Some(p.trim()) == self.native_prompt.map(str::trim))
            && self.reply.is_none_or(|text| {
                self.native_replies
                    .last()
                    .is_some_and(|s| s.trim() == text.trim())
            })
    }
}

pub const LINES: Provider = Provider {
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
