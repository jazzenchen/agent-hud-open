//! CLI images are blocks of the prompt. Other kinds of uploaded files
//! keep their paths in the text, as for clients without image input.
use super::Provider;
use crate::acp::{AcpError, Image, Prompt};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, io::Read, path::PathBuf};

pub(in crate::delivery) fn prompt(
    provider: Provider,
    text: &str,
    paths: &[PathBuf],
) -> Result<Prompt, AcpError> {
    let mut prompt = Prompt::from(text);
    if provider != Provider::Grok {
        return Ok(prompt);
    }
    prompt.turn_id = Some(uuid::Uuid::new_v4().to_string());
    // A nearby upload can be gigabytes. Limit the aggregate we will
    // inline to one relayed upload, including on a queued send.
    let mut left = crate::delivery::uploads::RELAYED_BYTES;
    for path in paths {
        let missing = || AcpError::Failed("An attached picture is no longer readable".into());
        let too_large =
            || AcpError::Unsupported("The attached pictures are too large to send inline".into());
        let meta = path.symlink_metadata().map_err(|_| missing())?;
        if !path.is_absolute() || !meta.is_file() {
            return Err(missing());
        }
        if meta.len() > left {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|file| file.take(left + 1).read_to_end(&mut bytes))
            .map_err(|_| missing())?;
        left = left.checked_sub(bytes.len() as u64).ok_or_else(too_large)?;
        let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "image/png"
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            "image/jpeg"
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            "image/gif"
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            "image/webp"
        } else {
            return Err(AcpError::Failed(
                "An attachment is not a supported picture".into(),
            ));
        };
        prompt.images.push(Image {
            mime_type: mime.into(),
            data: STANDARD.encode(bytes),
        });
    }
    Ok(prompt)
}
