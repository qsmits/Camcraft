//! The lathe control point at post time (#630): which operations post
//! a nose-centre path, which nose contacts their cut needs, whether the
//! tool's orientation can present them, and the converted path.
//!
//! The toolpath the generator caches stays the nose-centre truth - the
//! verifier, the stock sim and the gouge laws judge it unchanged. Only
//! the stream handed to the post is converted, here, once, for every
//! lathe script: [`crate::post::nose_tip`] does the geometry.
//!
//! The contacts per operation family (the module law of
//! `camcraft_tools::orientation`): an outside turn rides diameters
//! from the -X side of the nose; facing cuts the free-end face from
//! its -Z side and runs inward, leading with -X; boring rides the
//! hole wall from the +X side. A ride along the bar also needs the
//! contact it leads with, read off the path itself (#8351): -Z toward
//! the chuck, +Z toward the free end, and both where the wall falls
//! away behind the edge. An orientation whose nose cannot
//! present every contact is refused by name, listing the ones that
//! fit - never posted as a cut that rubs or a tip touched off on the
//! wrong corner. Threading and form gauges are not nose-centre paths
//! (a V, a crown) and are posted as they always were.
//!
//! Grooving and parting (#641): the blade kernels' CL is the middle of
//! the tip edge, and a blade is touched off on a CORNER of it
//! (LinuxCNC Lathe User Information 4.2). The posted path is the CL
//! moved along Z by half the blade's width toward the corner its
//! orientation names (`orientation::blade_corner`; the tip line is
//! already the CL's radius, so X does not move). A code that states no
//! OD blade is refused by name.
//!
//! Provenance: LinuxCNC Lathe User Information (control point and
//! tool orientation, public docs); behaviour of PathPilot's own
//! orientation refusal, read as a syntax/behaviour reference only.
//! Our own design otherwise.

use std::borrow::Cow;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::operation::OpParams;
use crate::orientation::{self, Contact};
use crate::path_picks::PickRole;
use crate::tools::{Tool, ToolKind};
use crate::turning::direction;

/// Travel along Z under this is the lattice's rounding, not a cut (mm).
const ALONG: f64 = 1e-3;

/// The nose contacts an operation's cut needs along `path`, or None when
/// the operation does not post a nose-centre path at all. `origin` is the
/// WCS origin the radii are read from.
#[must_use]
pub fn nose_contacts(params: &OpParams, tool: &Tool, path: &Toolpath, origin: [f64; 3]) -> Option<Vec<Contact>> {
    if !matches!(tool.kind, ToolKind::Turning | ToolKind::Bore) {
        return None;
    }
    if matches!(params, OpParams::Facing { .. }) {
        return Some(vec![Contact::MinusZ, Contact::MinusX]);
    }
    let tolerance = params.nose_ride_tolerance()?;
    let inside = matches!(params, OpParams::BoringTurning { .. });
    let mut need = vec![direction::wall_contact(inside)];
    need.extend(along_contacts(params, tolerance, path, origin, inside));
    Some(need)
}

/// The contacts along Z that the cutting moves of `path` need: the one
/// they lead with, and the other one where the wall falls away. Every feed
/// is read, the one into a pass too: it cuts like the rest. Only the links
/// of a start or exit point are left out - they may run through air either
/// way, and the pick laws refuse one that cuts against the tool
/// (`turning::start_exit`) or judge it as a rapid (a bore's).
fn along_contacts(params: &OpParams, tolerance: f64, path: &Toolpath, origin: [f64; 3], inside: bool) -> Vec<Contact> {
    let rho = |p: Point3| (p.x - origin[0]).hypot(p.y - origin[1]);
    let picks = params.path_picks();
    let feed = |m: &Move| m.kind != MoveKind::Rapid;
    let first = path.moves.iter().position(feed).filter(|_| picks.first(PickRole::Start).is_some());
    let last = path.moves.iter().rposition(feed).filter(|_| picks.first(PickRole::Exit).is_some());
    let mut passes: Vec<Vec<&Move>> = Vec::new();
    let mut open = false;
    for (i, m) in path.moves.iter().enumerate() {
        if !feed(m) || Some(i) == first || Some(i) == last {
            open = false;
            continue;
        }
        if !std::mem::replace(&mut open, true) {
            passes.push(Vec::new());
        }
        if let Some(p) = passes.last_mut() {
            p.push(m);
        }
    }
    // A radial way in is no cut along the wall.
    for p in &mut passes {
        let lead = p.iter().take_while(|m| (m.to.z - m.from.z).abs() <= ALONG).count();
        p.drain(..lead);
    }
    let (mut up, mut down) = (0.0f64, 0.0f64);
    for m in passes.iter().flatten() {
        let dz = m.to.z - m.from.z;
        up += dz.max(0.0);
        down += (-dz).max(0.0);
    }
    let mut need = Vec::new();
    if up > ALONG {
        need.push(Contact::PlusZ);
    }
    if down > ALONG {
        need.push(Contact::MinusZ);
    }
    // One way only: a fall in cutting order needs the other contact too.
    if let [lead] = need[..] {
        let allowed = direction::fall_allowed(tolerance);
        let deep = passes.iter().filter(|p| !p.is_empty()).map(|p| {
            let radii = std::iter::once(rho(p[0].from)).chain(p.iter().map(|m| rho(m.to)));
            direction::fall(radii, inside)
        });
        if deep.fold(0.0f64, f64::max) > allowed + ALONG {
            need.push(if lead == Contact::PlusZ { Contact::MinusZ } else { Contact::PlusZ });
        }
    }
    need
}

/// The orientation `tool` posts `path` of `params` with, or a refusal by
/// name when its nose cannot present the cut's contacts. Ok(None) for an
/// operation that posts no nose centre.
pub fn checked_orientation(params: &OpParams, tool_name: &str, tool: &Tool, path: &Toolpath, origin: [f64; 3]) -> Result<Option<u8>, String> {
    let Some(need) = nose_contacts(params, tool, path, origin) else { return Ok(None) };
    let Some(q) = tool.lathe_orientation().filter(|q| orientation::is_valid(*q)) else {
        return Err(format!("tool '{tool_name}' states no lathe orientation (1-9) - set it in the tool editor"));
    };
    // #8351: code 9 names no insert, so it cannot say which way it cuts.
    let says_a_way = q != orientation::CENTRE || matches!(params, OpParams::Facing { .. });
    if says_a_way && need.iter().all(|c| orientation::covers(q, *c)) {
        return Ok(Some(q));
    }
    let needs: Vec<String> = need.iter().map(ToString::to_string).collect();
    let fit: Vec<String> = orientation::fitting(&need).iter().map(ToString::to_string).collect();
    Err(format!(
        "a {} cut needs the {} nose contact{}, which call for orientation [{}]; tool '{tool_name}' is orientation {q} - \
         set the tool's orientation to match how it is mounted, or pick a tool that is",
        params.kind(),
        needs.join(" and "),
        if need.len() > 1 { "s" } else { "" },
        fit.join(", "),
    ))
}

/// Whether `params` posts a blade's tip edge (#641): grooving and
/// parting, cut with a grooving blade.
#[must_use]
pub fn is_blade_cut(params: &OpParams, tool: &Tool) -> bool {
    tool.kind == ToolKind::Groove
        && matches!(params, OpParams::GrooveRough { .. } | OpParams::GrooveFinish { .. } | OpParams::Part { .. })
}

/// The blade's touched-off corner as (orientation, Z shift in mm from
/// the middle of the tip edge), or a refusal by name when the code
/// states no OD blade or the width is no width. Ok(None) for a cut
/// that is not a blade's.
pub fn checked_blade_corner(params: &OpParams, tool_name: &str, tool: &Tool) -> Result<Option<(u8, f64)>, String> {
    if !is_blade_cut(params, tool) {
        return Ok(None);
    }
    let Some(q) = tool.lathe_orientation() else {
        return Err(format!("blade '{tool_name}' states no touched-off corner - set its lathe orientation in the tool editor"));
    };
    let Some(side) = orientation::blade_corner(q) else {
        let fit: Vec<String> = orientation::BLADE_FITTING.iter().map(ToString::to_string).collect();
        return Err(format!(
            "a {} plunges an OD blade toward the axis, touched off on a corner or the centre of its tip edge, which \
             call for orientation [{}]; blade '{tool_name}' is orientation {q} (an ID or face blade) - set the \
             orientation to the corner it was touched off on, or pick a blade that is",
            params.kind(),
            fit.join(", "),
        ));
    };
    let w = tool.width;
    if !w.is_finite() || w <= 0.0 {
        return Err(format!("blade '{tool_name}' has no usable width to find its corner by"));
    }
    Ok(Some((q, side * w * 0.5)))
}

/// How far the touched-off point stands from the point that a path of
/// `params` carries, as (radius, Z) in mm; none for a tool whose path
/// carries that point itself.
pub(super) fn tip_shift(params: &OpParams, tool: &Tool) -> (f64, f64) {
    let q = tool.lathe_orientation().unwrap_or(orientation::CENTRE);
    if is_blade_cut(params, tool) {
        return (0.0, orientation::blade_corner(q).unwrap_or(0.0) * tool.width * 0.5);
    }
    let rides = matches!(params, OpParams::Facing { .. }) || params.nose_ride_tolerance().is_some();
    let (r, z) = if rides { orientation::tip_offset(q).unwrap_or((0.0, 0.0)) } else { (0.0, 0.0) };
    (r * tool.nose_radius, z * tool.nose_radius)
}

/// The path the post is handed, and the orientation it was converted
/// for: the control-point path for a nose-centre operation, the
/// touched-off corner's path for a blade's (#641), the cached path
/// itself for every other one.
pub fn posted_path<'a>(
    params: &OpParams,
    tool_name: &str,
    tool: &Tool,
    path: &'a Toolpath,
    origin: [f64; 3],
) -> Result<(Cow<'a, Toolpath>, Option<u8>), String> {
    if let Some((q, dz)) = checked_blade_corner(params, tool_name, tool)? {
        let posted = crate::post::nose_tip::control_point_path(path, (0.0, dz), origin)
            .map_err(|e| format!("the touched-off corner for orientation {q}: {e}"))?;
        return Ok((Cow::Owned(posted), Some(q)));
    }
    let Some(q) = checked_orientation(params, tool_name, tool, path, origin)? else {
        return Ok((Cow::Borrowed(path), None));
    };
    let (ox, oz) = orientation::tip_offset(q).unwrap_or((0.0, 0.0));
    let r = tool.nose_radius;
    if !r.is_finite() || r < 0.0 {
        return Err(format!("tool '{tool_name}' has no usable nose radius"));
    }
    let posted = crate::post::nose_tip::control_point_path(path, (r * ox, r * oz), origin)
        .map_err(|e| format!("the control point for orientation {q}: {e}"))?;
    Ok((Cow::Owned(posted), Some(q)))
}
