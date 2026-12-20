//! The torch dwell law (#5053), split from `cnc_torch.rs` to keep that
//! file under the 400-line rule: a dwell is legal only while a torch is
//! lit, and a post script with no `onTorchDwell` refuses it by name.

use super::{who, TorchLaw};
use crate::post::js::Script;
use serde_json::Value;
use std::collections::BTreeMap;

impl TorchLaw {
    /// A torch dwell (#5053): legal only while a torch is lit. True when
    /// `onTorchDwell` may fire; a script without it is refused by name -
    /// a dwell is never dropped.
    pub fn dwell(&self, secs: f64, s: &Script, base: &BTreeMap<String, Value>, warnings: &mut Vec<String>) -> bool {
        let w = who(base);
        let Some(c) = self.lit else {
            warnings.push(format!("{w}plasma: {} with no torch lit - refused", crate::cl::torch_dwell_word(secs)));
            return false;
        };
        if !s.hook_exists("onTorchDwell") {
            warnings.push(format!(
                "{w}plasma: this post script does not define onTorchDwell, so it cannot hold the torch still at a corner of C{c} where the corner rule asks for a dwell - use a post that can, or clear the dwell"
            ));
            return false;
        }
        true
    }
}
