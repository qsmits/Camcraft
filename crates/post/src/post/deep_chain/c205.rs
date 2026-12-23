//! Cycle 205 UNIVERSAL PECKING (DIN/ISO: G205) for the two Heidenhain posts (#4095): the
//! host script that says for which hole of the deep-hole pecking group the control makes the
//! hole's chain itself, gives the Q values of the cycle, builds the control's moves from the
//! Q values that are written, and compares each move of the chain with them. A hole that the
//! cycle does not surely make as the chain stays the chain.
//!
//! Provenance (behaviour only, our own words and code): HEIDENHAIN iTNC 530 User's Manual
//! 533 190-22 (NC 340 49x-03) pp. 346-348 and its DIN/ISO edition 533 188-22 pp. 306-308;
//! iTNC 530 Cycle Programming 670388-24 (NC 60642x-04) pp. 89-92; TNC 640 Cycle Programming
//! 892905-26 pp. 98-104 and Machining Cycles 1303406-22 pp. 95-101; and our own Test Run
//! records of an iTNC 530 programming station with NC 606425-04
//! (docs/decisions/4095-native-205.md). No vendor text and no vendor code.

/// The host script, loaded for every post; only a post that calls it is changed by it.
pub(in crate::post) const C205_JS: &str = r#"
// #4095: cycle 205 UNIVERSAL PECKING (DIN/ISO: G205) for the two Heidenhain posts.
// A hole of the deep-hole pecking group reaches a post as the plain moves of its chain
// (crates/motion drilling::deep_peck). These helpers say for which holes the control makes
// that chain itself, give the Q values of the cycle, build from those Q values the moves
// that the control makes, and compare each move of the chain with them.
//
// The cycle, with Q203 = the R plane and Q200 = 0:
// 1. With Q379 above zero the tool feeds at Q253 from R to R - Q379.
// 2. The first plunging depth Q202 counts from there. From the second one the plunging
//    depth is Q212 less each time, but not less than Q205. The last one ends on Q201.
// 3. Inside a plunging depth, with Q257 above zero, the tool feeds Q257, moves back Q256
//    (iTNC 530: at 3000 mm/min, 670388-24 p. 92; the chain makes this move a rapid) and feeds on. The count starts again at each plunging depth.
// 4. After a plunging depth that is not the last one the tool moves to R, then to Q258
//    above the depth it left, at rapid (Q208 = 99999.999, Q373 = 0), and feeds on.
// 5. After the last plunging depth the tool moves to R.
// What the station shows and the chain does not do: a chip break that falls on a plunging
// depth, or on the bottom, is made there too (back Q256, down Q256). Such a hole stays the
// chain. So does a hole with a value that is not a whole number of micrometres (the
// resolution of the stream), and a hole with a chip break or a last plunging depth less than
// 0.01 mm from a plunging depth.
var C205_TOL = 1e-6;
var _c205 = null;      // the numbers of the section: { g, depths, at, open }
var _c205Open = null;  // the hole that cycle 205 makes now: { x, y, r, q, steps, up, dead, why }

// The section's PARAM DeepPeck, "R P0 D M C H A S Fpre F : depth depth ..." (mm, mm/min; one
// depth below R for each hole, in hole order), or nothing: the section has no such hole.
function c205Section(text) {
  _c205 = null;
  _c205Open = null;
  var parts = typeof text === "string" ? text.split(":") : [];
  if (parts.length !== 2) return;
  var g = parts[0].trim().split(/\s+/).map(Number), d = parts[1].trim().split(/\s+/).map(Number);
  if (g.length !== 10 || !g.concat(d).every(function (x) { return isFinite(x); })) return;
  _c205 = { g: { R: g[0], P0: g[1], D: g[2], M: g[3], C: g[4], H: g[5], A: g[6], S: g[7], Fpre: g[8], F: g[9] }, depths: d, at: 0, open: null };
}
// A length in whole micrometres, or NaN when it is not one or is out of the control's range.
function _c205Um(v) {
  var u = Math.round(v * 1000);
  return typeof v === "number" && isFinite(v) && Math.abs(v * 1000 - u) <= 1e-6 && Math.abs(u) <= 99999999 ? u : NaN;
}
// The Q values of one hole (R plane r, depth below it) in the order of the manuals, or null:
// the hole stays the chain on this control.
// - level "q257" has no Q379 and no Q253; "q379" adds them; "q208" adds Q208 and Q395;
//   "q373" adds Q373. Any other level has no cycle 205, or its list is not known.
// - A deepened start is written for an iTNC 530 only: a TNC 640 manual moves the start of drilling
//   and the chip removal position with Q379 and Q200 (892905-26 pp. 102-104), a later one does not
//   (1303406-22 pp. 96, 100), and none of these controls ran.
// - Chip breaking is written where the motion is proved (iTNC 530 60642x-04, on the station)
//   or stated (the "q373" manuals: the count starts again at each plunging depth).
function _c205Q(level, itnc, g, r, depth) {
  var deep = level === "q379" || level === "q208" || level === "q373", late = level === "q208" || level === "q373";
  if (!deep && level !== "q257") return null;
  if (g.S > 0 && !(deep && itnc)) return null;
  if (g.C > 0 && !(late && (itnc || level === "q373"))) return null;
  var q = [[200, 0], [201, -depth], [206, g.F], [202, g.P0], [203, r], [204, 0], [212, g.D], [205, g.M],
    [258, g.A], [259, g.A], [257, g.C], [256, g.C > 0 ? g.H : 0.2], [211, 0]];
  if (deep) q.push([379, g.S], [253, g.S > 0 && g.Fpre > 0 ? g.Fpre : g.F]);
  if (late) q.push([208, 99999.999], [395, 0]);
  if (level === "q373") q.push([373, 0]);
  return q;
}
// The moves that the control makes for the Q values q, as [{ rapid, z, f, hop }], in whole
// micrometres from the values as they are written. hop: the retract of a chip break, straight up in
// the hole at the control's own feed; the chain's rapid on the same path is the one named difference. null: the cycle is not surely the chain
// (see the head of this file). A string: a value that this model does not follow.
// loose: the true depth is not a whole number of micrometres, so a plunging depth that
// lies on the written bottom may lie above the true one.
function _c205Steps(q, loose) {
  var v = {}, u = {}, i, n, lens = [201, 202, 203, 212, 205, 258, 259, 257, 256, 379];
  for (i = 0; i < q.length; ++i) { n = q[i][0]; v[n] = Number(q[i][1]); u[n] = _c205Um(v[n]); }
  for (i = 0; i < lens.length; ++i) if (v[lens[i]] !== undefined && u[lens[i]] !== u[lens[i]]) return null;
  if (v[200] !== 0 || v[204] !== 0 || v[211] !== 0 || v[258] !== v[259] || (v[395] || 0) !== 0 || (v[373] || 0) !== 0) {
    return "Q200, Q204, Q211, Q395 or Q373 is not zero, or Q258 is not Q259";
  }
  var top = u[203], bottom = top + u[201], S = u[379] || 0, C = u[257], H = u[256], A = u[258], D = u[212], M = u[205];
  var F = v[206], pre = v[253], fast = v[208] === undefined || v[208] >= 99999, back = v[208] > 0 ? v[208] : F;
  function up() { return fast ? { rapid: true, z: top / 1000 } : { rapid: false, z: top / 1000, f: back }; }
  if (!(F > 0) || !(u[202] > 0) || !(A > 0) || D < 0 || M < 0 || M > u[202] || (D > 0 && !(M > 0)) || C < 0 || S < 0 ||
      (C > 0 && !(H >= 100 && H < C)) || (S > 0 && !(pre > 0)) || !(top - S - bottom >= 10)) return null;
  var steps = [], prev = top - S, peck = u[202], last = false, target, cut, k, m;
  if (S > 0) steps.push({ rapid: false, z: prev / 1000, f: pre });
  for (k = 1; k <= 4096 && !last; ++k) {
    if (k >= 2 && D > 0) peck = Math.max(peck - D, M);
    target = prev - peck;
    m = target - bottom;
    if ((m > 0 && m < 10) || (m === 0 && loose)) return null;
    if (m <= 0) { target = bottom; last = true; }
    for (cut = prev - C; C > 0 && cut > target - 10; cut -= C) {
      if (cut < target + 10 || steps.length > 20000) return null;
      steps.push({ rapid: false, z: cut / 1000, f: F }, { rapid: false, hop: true, z: (cut + H) / 1000, f: 3000 });
    }
    steps.push({ rapid: false, z: target / 1000, f: F });
    if (!last) {
      if (!(A < peck)) return null;
      steps.push(up(), { rapid: true, z: (target + A) / 1000 });
      prev = target;
    }
  }
  if (!last) return null;
  if (!fast) steps.push(up());
  return steps;
}
// A Q word as the control reads it: [number, value]. NaN: the text is no such word.
function _c205Read(word) {
  var m = /^Q(\d+)=([+-]?\d+(?:\.\d+)?)$/.exec(String(word));
  return m === null ? [NaN, NaN] : [Number(m[1]), Number(m[2])];
}
// p: the properties of a feed move. When it is the first feed of a hole of the section (straight
// down from R), the answer is { x, y, r, words, steps } for a hole that cycle 205 makes (steps is a
// string when the model does not follow the values), else null: the move is written as it is.
function c205Hole(p, level, itnc, io) {
  var s = _c205, T = C205_TOL, x = Number(p.StartX), y = Number(p.StartY), r = Number(p.StartZ);
  if (s === null || p.A !== undefined || p.B !== undefined || p.C !== undefined) return null;
  if (!(Math.abs(p.X - x) <= T && Math.abs(p.Y - y) <= T && p.Z < r - T)) return null;
  var o = s.open;
  if (o !== null && !o.done && Math.abs(x - o.x) <= T && Math.abs(y - o.y) <= T) {
    // A later feed of the chain hole that is open. Its feed to the bottom ends the hole.
    if (p.Z <= o.bottom + 0.0011) o.done = true;
    return null;
  }
  if (Math.abs(r - s.g.R) > T) return null;  // each hole starts with a feed from R
  var d = Number(s.depths[s.at++]), du = Math.round(d * 1000), off = Math.abs(d * 1000 - du);
  if (!(d > 0)) return null;
  var q = off > 0.499 ? null : _c205Q(level, itnc, s.g, r, du / 1000);
  // The words as the post writes them, and the values that the control reads from them.
  var words = q === null ? null : io.words(q);
  var steps = q === null ? null : _c205Steps(words.map(_c205Read), off > 1e-6);
  s.open = { x: x, y: y, bottom: r - du / 1000, done: steps !== null || p.Z <= r - du / 1000 + 0.0011 };
  return steps === null ? null : { x: x, y: y, r: r, words: words, steps: steps, up: false, dead: false, why: "" };
}
// One move while the cycle 205 hole h is open. True: it is the cycle's own next move, nothing
// is written. False: the hole is over and the tool stands where the control stands; the caller
// treats the move as any other. h.why is set when the move is not the cycle's; the rest of the
// hole is then taken (true) without a second message.
function c205Move(h, p, rapid, io) {
  var T = C205_TOL, same = Math.abs(p.X - h.x) <= T && Math.abs(p.Y - h.y) <= T;
  var axial = same && Math.abs(p.StartX - h.x) <= T && Math.abs(p.StartY - h.y) <= T;
  if (h.dead) return same && p.Z <= h.r + T;
  if (h.steps.length) {
    var step = h.steps[0];
    if (axial && p.Z <= h.r + T && (step.hop === true || step.rapid) === rapid && Math.abs(io.z(p.Z) - step.z) <= T &&
        (rapid || Math.abs(io.f(p.FeedRate) - step.f) <= T * Math.max(1, step.f))) { h.steps.shift(); return true; }
    h.why = axial && p.Z <= h.r + T ? "the hole chain is not the motion of cycle 205" : "the hole chain leaves the hole before cycle 205 ends";
  } else if (h.up) {
    // The chain is back at R, where the cycle ends. A rapid that stays there moves nothing.
    return rapid && axial && Math.abs(p.Z - h.r) <= T;
  } else if (rapid && axial && p.Z >= h.r - T) {
    // The retract of the chain: to R (the cycle's own), or straight on to a plane above R.
    h.up = true;
    return p.Z <= h.r + T;
  } else {
    h.why = "the hole chain does not retract to R after the last plunging depth of cycle 205";
  }
  h.dead = true;
  return same && p.Z <= h.r + T;
}
// One move of a section, for a post that writes cycle 205 (level: the dialect's drillC205;
// model: the control's model name). write(hole) writes the cycle definition and its call for
// a hole at R; false: the post refused it. fail(why) reports a refusal. words(q) gives the Q words
// as the post writes them; z(Z) and f(feed) give the numbers that the post writes for a plain move.
// io: { words, z, f, write, fail }. True: the move is the cycle's own and the post writes nothing
// for it. False: the post writes the move as it is.
function c205Take(p, rapid, level, model, io) {
  var h = _c205Open;
  if (h !== null) {
    var took = c205Move(h, p, rapid, io);
    if (h.why) { io.fail(h.why); h.why = ""; }
    if (took) return true;
    _c205Open = null;
  }
  if (rapid) return false;
  h = c205Hole(p, level, model === "iTNC 530", io);
  if (h === null) return false;
  _c205Open = h;
  if (typeof h.steps === "string") { io.fail(h.steps); h.dead = true; return true; }
  if (!io.write(h)) { h.dead = true; return true; }
  return c205Take(p, false, level, model, io);
}
// Each record that is no straight move passes the comparison by. While cycle 205 owes moves of its
// chain, such a record would post after the whole cycle: it is refused before its hook runs. The
// post calls this one time, after its hooks are defined.
function c205Watch(fail) {
  ["onCircular", "onCycle", "onCyclePoint", "onCycleEnd", "onDwell", "onParameter", "onToolChange", "onSpindleSpeed", "onSection",
    "onRadiusCompensation", "onThreadCycle", "onProbe", "onProbeMove", "onProbeRetreat", "onProbeGuard", "onProbeResult",
    "onPartLoading", "onPartUnloading", "onPartTransfer"].forEach(function (name) {
    var hook = globalThis[name];
    if (typeof hook !== "function") return;
    globalThis[name] = function () {
      var h = _c205Open;
      if (h !== null && !h.dead && !h.up) { h.dead = true; fail("a record (" + name + ") comes before the hole chain of cycle 205 ends"); }
      return hook.apply(this, arguments);
    };
  });
}
// The section ends: a cycle whose chain did not come back to R is refused.
function c205End(fail) {
  var h = _c205Open;
  _c205 = null;
  _c205Open = null;
  if (h !== null && !h.dead && !h.up) fail("the hole chain ends before it retracts to R after cycle 205");
}
"#;
