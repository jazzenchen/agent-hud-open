//! What the install record says of a provider's clients. The record's own
//! types are the brand's (`brand::install`).
use super::{Client, Kind, Provider};
pub use crate::brand::install::{at_least, older, version_numbers, Install, Problem, Source};

/// The record's line for `client`: its command line's for a command line,
/// its application's otherwise (an app the record calls a desktop app may be
/// the provider's IDE, and the provider knows which).
pub fn line<'a>(record: &'a [Install], client: &Client) -> Option<&'a Install> {
    record.iter().find(|install| {
        install.client == client.id && (install.surface == Kind::Cli) == (client.kind == Kind::Cli)
    })
}

/// Whether `provider`'s client of `kind` is found in `record`.
pub fn installed(record: &[Install], provider: &Provider, kind: Kind) -> bool {
    version_line(record, provider, kind).is_some()
}

fn version_line<'a>(record: &'a [Install], provider: &Provider, kind: Kind) -> Option<&'a Install> {
    let client = provider.client(kind)?;
    line(record, client).filter(|install| install.found)
}

/// The version found of `provider`'s client of `kind`.
pub fn version<'a>(record: &'a [Install], provider: &Provider, kind: Kind) -> Option<&'a str> {
    version_line(record, provider, kind)?.version.as_deref()
}
