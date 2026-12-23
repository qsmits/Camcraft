//! The engine's PARAM doors: a stream parameter that asks for something a
//! script must declare it can write, refused by name - a counted warning,
//! never silent - when the script does not declare it (#110, #150, #33,
//! #533, #542, #629, #7127, #988, #5137; the wire tab cut, flow slice
//! 53c-2). Moved out of `engine.rs` unchanged (flow slice 53c-2 prep);
//! each door's own issue is named at it.
//!
//! Provenance: this engine's manifest-flag refusal pattern; our own code.

use super::super::js::{is_true, Script};
use super::super::{manual_load, tap_hand, AfterOperation, PostError};
use serde_json::Value;
use std::collections::BTreeMap;

/// What the doors read of the script once, before the records.
pub(super) struct Doors {
    /// #542: the manifest's `serves` names a sinker EDM.
    pub serves_sinker: bool,
    /// #7127: the script declares `manualLoadTools`.
    pub manual_load_voiced: bool,
    /// Flow slice 53c-2: the script declares `wireTabCut` - it reads
    /// `PARAM WirePass "tab cut"` and never prints the tab cut as a skim.
    pub tab_cut_voiced: bool,
}

impl Doors {
    pub(super) fn read(s: &mut Script, serves_sinker: bool) -> Result<Self, PostError> {
        Ok(Self {
            serves_sinker,
            manual_load_voiced: manual_load::voiced(s)?,
            tab_cut_voiced: is_true(&s.eval_src("typeof wireTabCut !== 'undefined' && wireTabCut === true")?),
        })
    }
}

/// "operation <name>: " of the running params, or nothing.
fn who(base: &BTreeMap<String, Value>) -> String {
    let op = base.get("OperationName").and_then(Value::as_str).unwrap_or("");
    if op.is_empty() { String::new() } else { format!("operation {op}: ") }
}

/// The doors of one `PARAM name value`; `setup_change`: the record just
/// before it is a `PARAM SetupChange` (#1532).
pub(super) fn check(s: &Script, d: &Doors, (name, value): (&str, &Value), base: &BTreeMap<String, Value>, setup_change: bool, warnings: &mut Vec<String>) {
    let who = || who(base);
    // A post that does not declare `coolantModes` would post an
    // Off / Mist / Through-tool ask as its own flood (#150).
    if name == "Coolant" && !s.reads_coolant() {
        warnings.push(format!(
            "{}asks {} coolant, but this post script does not declare coolantModes (it does not read PARAM Coolant) - set the operation's coolant to Flood or use a post that reads it",
            who(),
            value.as_str().unwrap_or("non-flood")
        ));
    }
    // A post that does not declare `afterModes` would run straight on
    // past an operator's stop or trip home (#110). #1532: the stop of a
    // setup change (its PARAM SetupChange rides just ahead of the
    // AfterOperation ask) is refused in the re-clamp's own words, once,
    // not as an op's stop.
    if name == "SetupChange" && !s.reads_after_operation() {
        warnings.push(format!(
            "{}the program changes to setup '{}' after it, and this post script does not declare afterModes, so it cannot stop for the re-clamp - choose Run straight on or One file per setup under Between setups, or use a post that reads it",
            who(),
            value.as_str().unwrap_or("")
        ));
    }
    if name == "AfterOperation" && !s.reads_after_operation() && !setup_change {
        warnings.push(format!(
            "{}asks {} after it, but this post script does not declare afterModes (it does not read PARAM AfterOperation) - set the operation to Continue or use a post that reads it",
            who(),
            AfterOperation::describe_word(value.as_str().unwrap_or(""))
        ));
    }
    // A C-axis live-tool section (issue #33) posted through a script that
    // cannot voice it would come out as XYZ for a tool that is not there.
    if name == "LiveTool" && !s.voices_live_tooling() {
        warnings.push(format!(
            "{}is C-axis live-tool work (the spindle turns as C under a radial live tool), but this post script does not declare liveTooling - use a lathe post that voices the C axis",
            who()
        ));
    }
    // A wire EDM section (#533) through a script that does not voice one
    // would post the wire path as a cutting move.
    if name == "EdmCondition" && !s.voices_wire_edm() {
        warnings.push(format!("{}is wire EDM work, but this post script does not declare wireEdm - use a wire EDM post", who()));
    }
    // Flow slice 53c-2: a punch cut back and forth from one tab marks
    // its tab cut; a script that does not read the mark would print the
    // tab cut's condition as one more skim.
    if name == "WirePass" && !d.tab_cut_voiced {
        warnings.push(format!(
            "{}is a punch cut back and forth from one tab, but this post script does not declare wireTabCut - its tab cut would read as a skim; use the generic wire ISO or the Sodick wire post",
            who()
        ));
    }
    // A sinker burn (#542) through a script that does not serve a sinker
    // would post the burn as a cutting plunge.
    if name == "SinkerCondition" && !d.serves_sinker {
        warnings.push(format!(
            "{}is sinker EDM work, but this post script does not serve a sinker EDM (serves = [\"sinker_edm\"]) - use a sinker EDM post",
            who()
        ));
    }
    // A thread whose hand needs the spindle reversed (#629), posted
    // through a script that cannot voice it, would come out under M03.
    if name == "SpindleDirection" && value.as_str() == Some("reverse") && !s.voices_thread_hands() {
        warnings.push(format!(
            "{}cuts a thread that needs the spindle reversed (M04) for its hand, but this post script does not declare threadHands - it would cut the other hand; use a lathe post that states the thread's hand",
            who()
        ));
    }
    // #7127: a tool loaded by hand through a script that would call the
    // changer for it.
    if name == manual_load::PARAM && !d.manual_load_voiced {
        warnings.push(manual_load::unvoiced(base));
    }
    // A left-hand-cut mill (#988) through a script that cannot start M04
    // would turn the cutter backwards.
    if name == "MillSpindle" && value.as_str() == Some("reverse") && !s.voices_mill_spindle_reverse() {
        warnings.push(format!(
            "{}runs a left-hand-cut mill that needs the spindle reversed (M04), but this post script does not declare millSpindleReverse - it would turn the cutter backwards",
            who()
        ));
    }
    // #5137: a left-hand tap through a script that cannot write a
    // left-hand cycle would tap right-hand (G84).
    if name == tap_hand::PARAM && tap_hand::asks_left(value) && !s.voices_left_hand_tapping() {
        warnings.push(tap_hand::unvoiced(base.get("OperationName").and_then(Value::as_str).unwrap_or("")));
    }
}
