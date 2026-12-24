//! What a person reads of a refused or warned post: one function for each place
//! of the window that shows such a text (the Post window, the Issues card, the
//! toast, the Details notice). The gate and the engine put their own words round
//! the reason; those stay in the text that MCP, scripts and the log get.
//!
//! The mark of a script's message (#8383) says that the text is not CamCraft's
//! own. A person sees that in plain words: [`SCRIPT_SAYS`] and the text in quotes.
//! Provenance: our own wording over our own gate and engine text.

use camcraft_app::post::engine::{SCRIPT_MESSAGE_PREFIX, format_script_text};

/// The heads that the gates put before a reason: at its start and nowhere else.
const HEADS: [&str; 2] = ["Agie Wire EDM post blocked - ", "post blocked - "];
/// What stands right before the text of a script error (`PostError::shown`).
const ENGINE: &str = "post engine: post script: ";
/// The end of the line that counts swallowed records; a list can follow it.
const SWALLOWED: &str = "the program is incomplete and was not written; ";

/// The words before a text that a post script wrote.
pub(crate) const SCRIPT_SAYS: &str = "The post script says: ";

/// `why` without the words of the gate and the engine: the "post blocked" head,
/// the count of the warnings, and the place and the call stack of a script error.
///
/// Nothing else goes. CamCraft's own part ends at the first script mark; a script
/// error is read only where that part ends with the engine's words, so no words in
/// a name or in a script's message can take a finding away.
///
/// What a script wrote stands in quotes after [`SCRIPT_SAYS`]. The list of a
/// refusal has no sign where a script's message ends, so all that follows the
/// first mark is in the quotes: a script's text can never read as CamCraft's own.
pub(crate) fn shop_text(why: &str) -> String {
    let (own, said) = why.split_at(why.find(SCRIPT_MESSAGE_PREFIX).unwrap_or(why.len()));
    let (own, said) = match own.strip_suffix(ENGINE) {
        Some(own) => (own, script_reason(said)),
        None => (own, said.into()),
    };
    let own = own_words(own, said.matches("; ").count());
    if said.is_empty() {
        return own.trim().to_owned();
    }
    let said = said.replace(SCRIPT_MESSAGE_PREFIX, "").replace('"', "'");
    format!("{}{SCRIPT_SAYS}\"{}\"", own.trim_start(), said.trim().trim_end_matches('.'))
}

/// One finding of the refusal `reason`. The data of a finding has the text alone;
/// the reason has the mark when a script wrote it.
pub(super) fn finding_text(reason: &str, text: &str) -> String {
    let marked = format_script_text(text);
    // CamCraft's own finding has no words of the gate; an operation can have
    // them in its name.
    if reason.contains(&marked) { shop_text(&marked) } else { text.to_owned() }
}

/// CamCraft's own part `own` without its head and its count. `more`: how many
/// more parts of the list stand after it.
fn own_words(own: &str, more: usize) -> String {
    let Some(body) = HEADS.iter().find_map(|head| own.strip_prefix(head)) else { return own.to_owned() };
    match count_in(body, more) {
        Some((from, to)) => format!("{}{}", &body[..from], &body[to..]),
        None => body.to_owned(),
    }
}

/// Where the count of the warnings stands in `body`: "3 warning(s): " or
/// "813 warning(s) in 6 group(s), ...: " (`post_refusal_groups::warning_list`), at
/// its start, after the name of a mount or an operation, or after the swallowed
/// records. A name can have such words too. So it is `None` when two places can be
/// the count, or when the list is shorter than the number: then all stays.
fn count_in(body: &str, more: usize) -> Option<(usize, usize)> {
    const WORD: &str = " warning(s)";
    let mut found = None;
    for (at, _) in body.match_indices(WORD) {
        let before = &body[..at];
        let from = before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let after = &body[at + WORD.len()..];
        let Some(list) = after.strip_prefix(": ").or_else(|| groups_head(after)) else { continue };
        let Ok(count) = before[from..].parse::<usize>() else { continue };
        let place = from == 0 || body[..from].ends_with(": ") || body[..from].ends_with(SWALLOWED);
        let grouped = !after.starts_with(": ");
        if !place || (!grouped && list.matches("; ").count() + more + 1 < count) {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some((from, body.len() - list.len()));
    }
    found
}

/// `after` behind " in 6 group(s), the largest first (...): ", when it starts so.
fn groups_head(after: &str) -> Option<&str> {
    let rest = after.strip_prefix(" in ")?;
    let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    rest.strip_prefix(" group(s), the largest first (preview_post lists each warning, verify each finding): ")
}

/// The text of a script error without the word "Error", the script's place and its
/// call stack. The mark stays. The engine writes the stack behind the words, on one
/// line since #8341.
fn script_reason(why: &str) -> std::borrow::Cow<'_, str> {
    let said = why.strip_prefix(SCRIPT_MESSAGE_PREFIX).unwrap_or(why);
    let said = said.strip_prefix("Error: ").unwrap_or(said);
    let place = said.match_indices(" (").find(|(i, _)| {
        let open = &said[i + 2..];
        open.split(')').next().is_some_and(|inside| inside.contains(".cps:"))
    });
    let end = [place.map(|(i, _)| i), said.find('\n'), said.find("    at ")].into_iter().flatten().min();
    format!("{SCRIPT_MESSAGE_PREFIX}{}", said[..end.unwrap_or(said.len())].trim_end()).into()
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
