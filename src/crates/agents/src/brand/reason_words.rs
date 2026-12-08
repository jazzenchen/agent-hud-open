//! What a pick's reason says to the person: in English, the key in the
//! catalogs, and in the language the app is written in now.
use super::pick::Reason;
use super::Kind;

/// Marks an English sentence as a key of the catalogs, which `told`
/// translates; the sentence itself is what a receipt carries.
const fn tr(key: &'static str) -> &'static str {
    key
}

impl Reason {
    /// The sentence for the person, in English: its key in the translations.
    pub fn words(self) -> &'static str {
        match self {
            Self::First => "Sent the usual way.",
            Self::FellBack => "The usual way was not available, so Agent HUD used the next one.",
            Self::StoodIn => "Another app of this agent, which shares its sessions, handled this.",
            Self::Off => "The only way to do this is one you have not turned on in Settings.",
            Self::NothingReady => "No app of this agent that can do this is installed and running.",
            Self::NotOurs => "Agent HUD can do this only in a session it started itself.",
            Self::OwnerUnknown => {
                "Agent HUD cannot tell which app this session belongs to, and not all of them can do this."
            }
            Self::CannotDo => "Agent HUD cannot do this with this agent.",
            Self::Unoffered => tr("The installed version of this agent's app does not offer this."),
            Self::ChosenCannot => tr("Only one app of this agent is chosen in Settings, and it cannot do this."),
            Self::NotChosen => tr("Only one app of this agent is chosen in Settings, and this session belongs to another."),
        }
    }
    /// As [`Self::words_for`], in the language the app is written in now.
    pub fn told(self, chosen: Option<Kind>) -> String {
        crate::l10n::tr(self.words_for(chosen))
    }
    /// The sentence for the person where one engine alone is chosen
    /// (`chosen`): a thing that does not go names the choice. As `words`
    /// where it went or nothing is chosen.
    pub fn words_for(self, chosen: Option<Kind>) -> &'static str {
        use Kind::*;
        let Some(kind) = chosen.filter(|_| !self.went()) else {
            return self.words();
        };
        match (self, kind) {
            (Self::ChosenCannot, Desktop) => tr("Only the desktop app is chosen for this agent in Settings, and it cannot do this."),
            (Self::ChosenCannot, Ide) => tr("Only the IDE is chosen for this agent in Settings, and it cannot do this."),
            (Self::ChosenCannot, Cli) => tr("Only the command line is chosen for this agent in Settings, and it cannot do this."),
            (Self::NotChosen, Desktop) => tr("Only the desktop app is chosen for this agent in Settings, and this session belongs to another app of it."),
            (Self::NotChosen, Ide) => tr("Only the IDE is chosen for this agent in Settings, and this session belongs to another app of it."),
            (Self::NotChosen, Cli) => tr("Only the command line is chosen for this agent in Settings, and this session belongs to another app of it."),
            (Self::Off, Desktop) => tr("Only the desktop app is chosen for this agent in Settings, and its way to do this is one you have not turned on."),
            (Self::Off, Ide) => tr("Only the IDE is chosen for this agent in Settings, and its way to do this is one you have not turned on."),
            (Self::Off, Cli) => tr("Only the command line is chosen for this agent in Settings, and its way to do this is one you have not turned on."),
            (Self::NothingReady, Desktop) => tr("Only the desktop app is chosen for this agent in Settings, and it is not installed or not running."),
            (Self::NothingReady, Ide) => tr("Only the IDE is chosen for this agent in Settings, and it is not installed or not running."),
            (Self::NothingReady, Cli) => tr("Only the command line is chosen for this agent in Settings, and it is not installed or too old."),
            (Self::NotOurs, Desktop) => tr("Only the desktop app is chosen for this agent in Settings, and it can do this only in a session Agent HUD started itself."),
            (Self::NotOurs, Ide) => tr("Only the IDE is chosen for this agent in Settings, and it can do this only in a session Agent HUD started itself."),
            (Self::NotOurs, Cli) => tr("Only the command line is chosen for this agent in Settings, and it can do this only in a session Agent HUD started itself."),
            (Self::Unoffered, Desktop) => tr("Only the desktop app is chosen for this agent in Settings, and the installed version of it does not offer this."),
            (Self::Unoffered, Ide) => tr("Only the IDE is chosen for this agent in Settings, and the installed version of it does not offer this."),
            (Self::Unoffered, Cli) => tr("Only the command line is chosen for this agent in Settings, and the installed version of it does not offer this."),
            _ => self.words(),
        }
    }
}
