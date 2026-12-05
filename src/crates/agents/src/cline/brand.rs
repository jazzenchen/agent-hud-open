//! Cline and Roo Code as brands, both only read. Roo Code is an editor
//! extension with no window or program of its own: it counts with the IDEs.
use crate::brand::read;
use crate::brand::{Brand, Engine, Kind, Sessions};

pub static CLINE: Brand = Brand {
    id: "cline",
    name: "Cline",
    engines: &[Engine {
        kind: Kind::Cli,
        id: "cline",
        name: "Cline",
        found: &super::CLINE_DISCOVERY,
        ways: &[&read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &["cline"],
};

pub static ROO: Brand = Brand {
    id: "roo-code",
    name: "Roo Code",
    engines: &[Engine {
        kind: Kind::Ide,
        id: "roo-code",
        name: "Roo Code",
        found: &super::ROO_DISCOVERY,
        ways: &[&read::FILES],
        fittings: &[],
    }],
    sessions: Sessions::Apart,
    agents: None,
    quota: &[],
};
