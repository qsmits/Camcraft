//! #7144: Mach3 and Mach4 posts declare `manualLoadTools = true` so a
//! hand-loaded tool gets load/unload stops (`(...)` + `M0`), never `Tn M6`.
//! Provenance: issue #7144, RS-274 / Mach3 & Mach4 M0 program stop.
//! Gate map: covers assets/posts/mach3.cps, assets/posts/mach4.cps,
//! camcraft_post::post::engine.

use camcraft_post::machine::parse_mch;
use camcraft_post::post::{engine, machine};

const MACH3: &str = include_str!("../../../../assets/posts/mach3.cps");
const MACH4: &str = include_str!("../../../../assets/posts/mach4.cps");
const MACHINE: &str = include_str!("../../../../assets/machines/3axis-vmc.mch");
const DRILL: &str = "PARAM SpindleSpeed 1500\nTOOL 4 DRILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 20000 10000 2000\nENDSECTION\n";

fn manual_drill() -> String {
    DRILL.replace("TOOL 4 DRILL", "PARAM ToolManualLoad 1\nTOOL 4 DRILL")
}

fn count(program: &str, line: &str) -> usize {
    program.lines().filter(|l| *l == line).count()
}

fn at(program: &str, line: &str) -> usize {
    program.lines().position(|l| l == line).unwrap_or_else(|| panic!("{line} missing:\n{program}"))
}

const LOAD: &str = "(LOAD T4 DRILL BY HAND - NO TOOL CHANGE)";
const UNLOAD: &str = "(REMOVE T4 DRILL BY HAND)";

#[test]
fn mach3_and_mach4_manual_tool_gets_load_and_unload_stops_and_no_m6() {
    let mch = parse_mch(MACHINE).expect("machine");
    let m = machine::mirror(&mch);

    for (name, cps) in [("mach3", MACH3), ("mach4", MACH4)] {
        let two_manual = format!("{}{}", manual_drill(), manual_drill());
        let out = engine::run(cps, &m, &two_manual).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(out.warnings.is_empty(), "{name}: {:?}", out.warnings);
        let prog = out.program;

        assert_eq!(count(&prog, "T4 M6"), 0, "{name}: no T4 M6:\n{prog}");
        assert_eq!(count(&prog, LOAD), 1, "{name}:\n{prog}");
        assert_eq!(count(&prog, UNLOAD), 1, "{name}:\n{prog}");
        let lines: Vec<_> = prog.lines().collect();
        let load = at(&prog, LOAD);
        assert_eq!(lines[load + 1], "M0", "{name}:\n{prog}");
        assert_eq!(lines[load - 1], "M5", "{name}:\n{prog}");
        assert_eq!(count(&prog, "G43 H4"), 2, "{name}:\n{prog}");
        assert!(load < at(&prog, "G43 H4"), "{name}:\n{prog}");
        let unload = at(&prog, UNLOAD);
        assert_eq!(lines[unload + 1], "M0", "{name}:\n{prog}");
        assert!(unload < at(&prog, "M30"), "{name}:\n{prog}");

        // Next changer tool comes after unload stop.
        let changer = format!("{}PARAM SpindleSpeed 2000\nTOOL 7 ENDMILL\nPARAM ClearancePlane 25.4\nPARAM RetractPlane 12.7\nSECTION\nRapid 10000 10000 2000\nENDSECTION\n", manual_drill());
        let next_prog = engine::run(cps, &m, &changer).expect("changer").program;
        assert_eq!(count(&next_prog, "T4 M6"), 0, "{name}:\n{next_prog}");
        assert!(at(&next_prog, UNLOAD) < at(&next_prog, "T7 M6"), "{name}:\n{next_prog}");

        // Unmarked tool still changes by M6.
        let unmarked = engine::run(cps, &m, DRILL).expect("unmarked").program;
        assert_eq!(count(&unmarked, "T4 M6"), 1, "{name}:\n{unmarked}");
        assert_eq!(count(&unmarked, LOAD), 0, "{name}:\n{unmarked}");
    }
}
