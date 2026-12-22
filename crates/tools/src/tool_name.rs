//! The one rule for the characters of a tool name (#8000), for each door
//! that a name enters by: the add, the rename, a library or a machine
//! table import, and the project load. A name reaches the post as one line
//! of a `TOOL` record, so a line break in it would add records.
//! Provenance: our own naming law; the rule and the words are those of the
//! tool rename (#4370).

/// Why `name` cannot be a tool name: it has a control character (a line
/// break, a tab, a bell). The text shows the name with that character
/// escaped. `None` when the name has none.
#[must_use]
pub fn refusal(name: &str) -> Option<String> {
    name.chars()
        .any(char::is_control)
        .then(|| format!("tool name '{}' has a control character", name.escape_debug()))
}

/// Why a stored tool entity cannot have the name `name`: no name, or the
/// [`refusal`] with what to change in the file.
#[must_use]
pub fn stored_refusal(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("a tool entity must be named".into());
    }
    refusal(name).map(|why| format!("{why}: remove it from the name, in the tool and in each operation that uses it"))
}
