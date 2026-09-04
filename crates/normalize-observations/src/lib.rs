//! Observations from a path.
//!
//! Every function here turns a file or directory into `(key, value, site)`
//! observations, one per site, for whoever wants to count them
//! ([`normalize_surprisal::report`] does, but the observations don't care).
//! Each reading sees some things and erases others; none is privileged, and
//! a new reading is a new function. [`code`] reads source code through
//! tree-sitter, [`layout`] reads directory contents. Another domain is
//! another module.

pub mod code;
pub mod layout;

use normalize_surprisal::Observation;

/// A group key. By convention the first element says what the rest is
/// about (a grammar name, `fs`, or whatever the reading chose).
pub type Key = Vec<String>;

/// One observation: a value under a key, at a site (`path:line:col`, a
/// directory path, or anything the reading wants to show).
pub type Obs = Observation<Key, String, String>;

/// A reading: a function from a path to observations, with a name and a
/// one-line description of its key and value.
pub struct Reading {
    pub name: &'static str,
    pub describe: &'static str,
    pub produce: fn(&std::path::Path) -> Result<Vec<Obs>, String>,
}

/// The readings this crate ships, in a sensible display order. Not a
/// complete list of anything.
pub fn readings() -> Vec<Reading> {
    vec![
        Reading {
            name: "position",
            describe: "key: grammar, parent kind, field; value: node kind or labelled token",
            produce: code::position,
        },
        Reading {
            name: "tokens",
            describe: "key: grammar, the previous two leaf tokens; value: the next leaf token",
            produce: code::tokens,
        },
        Reading {
            name: "names",
            describe: "key: grammar, parent kind, field; value: identifier text",
            produce: code::names,
        },
        Reading {
            name: "shapes",
            describe: "key: grammar; value: subtree shape (structure only, names and literals elided)",
            produce: code::shapes,
        },
        Reading {
            name: "layout",
            describe: "key: fs, depth, parent directory's layout; value: directory layout",
            produce: layout::layout,
        },
    ]
}
