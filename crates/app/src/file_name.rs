//! A name typed by the user as the name of one file in one folder: the one
//! check for each folder of the user's own files (machines, posts).
//!
//! Provenance: our own check, from Microsoft's published "Naming Files,
//! Paths, and Namespaces" (reserved characters and device names) and the 255
//! byte limit of a name on the common file systems. The rules of Windows hold
//! on every platform: a folder of files moves between machines.

use std::fmt;

/// The longest name, in bytes: under the 255 of the file systems, with room
/// for what the temp file of a save adds.
pub const MAX_BYTES: usize = 200;

/// Why a name is not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadName {
    Empty,
    /// It names a folder, a hidden file, or holds a control character.
    NotPlain(String),
    /// It holds a character that Windows keeps for itself.
    Character(String, char),
    /// A device of Windows, with or without an extension.
    Device(String),
    TooLong,
}

impl fmt::Display for BadName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadName::Empty => write!(f, "is empty"),
            BadName::NotPlain(n) => write!(f, "'{}' must be a plain name, not a path", n.replace(char::is_control, " ")),
            BadName::Character(n, c) => write!(f, "'{n}' has a {c} in it, which Windows does not allow"),
            BadName::Device(n) => write!(f, "'{n}' is a reserved Windows device name"),
            BadName::TooLong => write!(f, "is too long (more than {MAX_BYTES} bytes)"),
        }
    }
}

/// `name` as a plain file name that ends in `.ext` (added when missing).
pub fn plain(name: &str, ext: &str) -> Result<String, BadName> {
    let n = name.trim();
    if n.is_empty() {
        return Err(BadName::Empty);
    }
    if n.contains(['/', '\\', ':']) || n.starts_with('.') || n.chars().any(char::is_control) {
        return Err(BadName::NotPlain(n.to_owned()));
    }
    if let Some(c) = n.chars().find(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*')) {
        return Err(BadName::Character(n.to_owned(), c));
    }
    let lower = n.to_ascii_lowercase();
    if device(lower.split('.').next().unwrap_or_default().trim_end()) {
        return Err(BadName::Device(n.to_owned()));
    }
    let file = if lower.ends_with(&format!(".{ext}")) { n.to_owned() } else { format!("{n}.{ext}") };
    if file.len() > MAX_BYTES { Err(BadName::TooLong) } else { Ok(file) }
}

/// Whether `stem` (lower case) is a device of Windows.
fn device(stem: &str) -> bool {
    matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
        || ["com", "lpt"].iter().filter_map(|p| stem.strip_prefix(p)).any(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_name_gets_its_extension_once() {
        for (typed, file) in [("mill", "mill.mch"), (" my mill ", "my mill.mch"), ("Mill.MCH", "Mill.MCH"), ("v1.2", "v1.2.mch"), ("Fr\u{e4}se \u{d8}8", "Fr\u{e4}se \u{d8}8.mch")] {
            assert_eq!(plain(typed, "mch").as_deref(), Ok(file), "{typed:?}");
        }
    }

    /// The rules of Windows, on every platform.
    #[test]
    fn a_name_that_a_file_system_refuses_or_reads_otherwise_is_refused() {
        for bad in ["", "  ", "\u{a0}"] {
            assert_eq!(plain(bad, "mch"), Err(BadName::Empty), "{bad:?}");
        }
        for bad in ["..", "../x", "a/b", "a\\b", "C:x", "x:stream", ".hidden", "a\nb", "a\0b", "a\u{7f}b"] {
            assert_eq!(plain(bad, "mch"), Err(BadName::NotPlain(bad.to_owned())), "{bad:?}");
        }
        for bad in ["a<b", "a>b", "a\"b", "a|b", "a?b", "a*b"] {
            assert!(matches!(plain(bad, "mch"), Err(BadName::Character(..))), "{bad:?}");
        }
        for bad in ["CON", "nul", "Aux.mch", "PRN .mch", "com1", "LPT9.old.mch", "COM\u{b9}", "CONIN$", "conout$.mch"] {
            assert_eq!(plain(bad, "mch"), Err(BadName::Device(bad.to_owned())), "{bad:?}");
        }
        for good in ["CONSOLE", "COM0", "COM10", "LPT", "nulx", "my con"] {
            assert!(plain(good, "mch").is_ok(), "{good:?} is an ordinary name");
        }
    }

    #[test]
    fn the_length_counts_bytes_with_the_extension() {
        let longest = "a".repeat(MAX_BYTES - 4);
        assert!(plain(&longest, "mch").is_ok());
        assert_eq!(plain(&format!("{longest}a"), "mch"), Err(BadName::TooLong));
        assert_eq!(plain(&"\u{d8}".repeat(MAX_BYTES / 2), "mch"), Err(BadName::TooLong), "two bytes each");
    }

    /// A refusal is one line, also for a name that holds a line break.
    #[test]
    fn a_refusal_is_one_line() {
        let why = plain("a\nb", "mch").expect_err("refused").to_string();
        assert!(!why.contains('\n') && why.contains("plain name"), "{why}");
    }
}
