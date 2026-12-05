//! What a provider needs to know of one installation: the least it asks of
//! whatever finds programs on this computer. The search itself is platform's
//! (`discovery`, `os`), which will hand these over; nothing does yet.

use super::Kind;

/// One place a client is installed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    /// The provider's id.
    pub provider: &'static str,
    pub kind: Kind,
    pub origin: Origin,
    /// Where it is: the app's bundle or the program's path.
    pub path: String,
    /// As the client reports it, where it was asked.
    pub version: Option<String>,
}

/// Where an installation came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Installed as itself: an app, or a program on PATH or in its own folder.
    Own,
    /// A command line an editor extension brings with it, named by the
    /// editor (`"vscode"`). It counts as the provider's command line.
    Extension(String),
}

/// Whether `provider` has a client of `kind` among `found`.
pub fn installed(found: &[Install], provider: &str, kind: Kind) -> bool {
    found
        .iter()
        .any(|install| install.provider == provider && install.kind == kind)
}

/// The highest version found of `provider`'s client of `kind`.
pub fn version<'a>(found: &'a [Install], provider: &str, kind: Kind) -> Option<&'a str> {
    found
        .iter()
        .filter(|install| install.provider == provider && install.kind == kind)
        .filter_map(|install| install.version.as_deref())
        .max_by(|a, b| compare(a, b))
}

/// Whether version `has` is at least `needs`, number by number; a part that
/// is no number counts as zero.
pub fn at_least(has: &str, needs: &str) -> bool {
    compare(has, needs) != std::cmp::Ordering::Less
}

fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |version: &str| -> Vec<u64> {
        version
            .split(['.', '-', '+'])
            .map(|part| part.parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parts(a), parts(b));
    let width = a.len().max(b.len());
    let at = |parts: &[u64], index| parts.get(index).copied().unwrap_or(0);
    (0..width)
        .map(|index| at(&a, index).cmp(&at(&b, index)))
        .find(|order| order.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
}
