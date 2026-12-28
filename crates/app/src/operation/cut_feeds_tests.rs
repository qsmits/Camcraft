//! Provenance: our own tests.

use super::*;
use crate::operation::numbers::{Cut, follow};
use crate::operation::feed_hold::FeedHold;
use crate::operation::{KindInfo, SrcRef, seed_params};
use crate::project::ParamsDto;
use serde_json::Value;

/// Each number of the file whose name ends in `feed`, by its place there.
fn walk(v: &Value, at: &str, out: &mut Vec<(String, f64)>) {
    match v {
        Value::Object(map) => map.iter().for_each(|(k, v)| walk(v, &format!("{at}.{k}"), out)),
        Value::Number(n) if at.ends_with("feed") && !at.ends_with("infeed") => out.extend(n.as_f64().map(|n| (at.to_owned(), n))),
        _ => {}
    }
}

fn written(p: &OpParams) -> Vec<(String, f64)> {
    let mut out = Vec::new();
    walk(&serde_json::to_value(ParamsDto::from_params(p)).expect("json"), "", &mut out);
    out
}

/// The names with "feed" in the parameters of all kinds: feeds that go with the speed ...
const NAMES: [&str; 18] = [
    "feed", "plunge_feed", "finish_feed", "boundary_feed", "return_feed", "ramp_feed", "retract_feed", "preposition_feed",
    // ... a share of the feed, and words that are no feed ...
    "lead_feed_pct", "feed_opt", "feed_start", "infeed", "infeed_plan", "infeed_angle",
    // ... and those of a probe, a torch and an electrode, that turn no cutter.
    "fast_feed", "slow_feed", "small_hole_feed", "auto_feed",
];

/// No feed of a kind is forgotten: in a material with half the speed each one in the project file
/// that nobody marked goes to its half or lower. A return and a retract cut nothing: not here.
#[test]
fn each_feed_of_each_kind_goes_down_with_the_speed() {
    let base = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-1000-4FL").map(|(_, t)| t).expect("tool");
    let steel = Some(crate::tools::WorkMaterial::MildSteel);
    let row = crate::tool_cutting_rows::CuttingRow::plain(steel, 2000.0, 5000.0);
    let tool = crate::tools::Tool { rpm: 4000.0, feed: 5000.0, cutting: vec![row], ..base };
    let cut = |material| Cut { name: "T", tool: &tool, material, document: None, hold: FeedHold::default(), suggests: false };
    let (mut checked, mut none, mut new) = (0, Vec::new(), Vec::new());
    for (i, kind) in KindInfo::ALL.iter().enumerate() {
        let mut p = seed_params(i);
        if let OpParams::Contour { finish_feed, .. } = &mut p {
            *finish_feed = Some(500.0);
        }
        if let OpParams::Finish3D { boundary_feed, .. } = &mut p {
            *boundary_feed = Some(500.0);
        }
        if let OpParams::Adaptive2D { troch, .. } = &mut p {
            troch.return_feed = Some(900.0);
        }
        if let OpParams::Drill { deep_peck, .. } = &mut p {
            *deep_peck = Some(crate::cl::DeepPeck {
                decrement: 0.0,
                min_peck: 1.0,
                chip_break_depth: 0.0,
                chip_break_retract: 0.2,
                advance_stop: 0.5,
                start_depth: 3.0,
                preposition_feed: Some(40.0),
            });
        }
        if let Some(links) = p.links_mut() {
            (links.approach.ramp_feed, links.approach.plunge_feed, links.approach.retract_feed) = (400.0, 200.0, Some(700.0));
        }
        // Each field of the kind and of what it holds (a cycle, links, a lead, a finish) by its
        // name, also one that states nothing: a new one is not here, so it fails.
        let shown = format!("{p:?}");
        for name in shown.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).filter(|w| w.contains("feed") && w.chars().all(|c| !c.is_ascii_uppercase())) {
            if !NAMES.contains(&name) {
                new.push((kind.label, name.to_owned()));
            }
        }
        let its = !feeds(&p).is_empty() || crate::cutting_turn::css_op(&p);
        if !its {
            none.push(kind.label);
            continue;
        }
        let op = crate::schema::Operation {
            tool: "T".into(),
            src: SrcRef::Stock,
            params: p.clone(),
            stamp: None,
            setup: None,
            area: Default::default(),
            coolant: Default::default(),
            after: Default::default(),
            suppressed: false,
            spindle_rpm: None,
            origins: Default::default(),
        };
        let half = follow(&op, &op, &cut(None), &cut(steel), true, &[]).params;
        for ((what, was), (_, now)) in written(&p).into_iter().zip(written(&half)).filter(|((what, was), _)| *was > 0.0 && !what.ends_with("return_feed") && !what.ends_with("retract_feed")) {
            assert!(now <= was * 0.5, "{}: {what} from {was} to {now}", kind.label);
            checked += 1;
        }
    }
    assert!(new.is_empty(), "new feeds: {new:?}");
    // A turned thread feeds by its lead; a probe, a torch, a jet, a wire and an electrode turn no cutter.
    assert!(checked > 80 && none.len() == 9, "{checked} {none:?}");
}
