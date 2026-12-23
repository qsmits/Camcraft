//! Slice 42j pins: the law of a zero-point system, when two systems agree,
//! the shipped generic patterns, and the library file with systems and with
//! items that state the system they fit.

use super::{Datum, Fits, Pattern, SystemBody, ZeroPointSystem, shipped};
use crate::fixture_library::{self, ItemKind, Library, LibraryItem, add_entries, library_text, parse_library};
use crate::geometry::{IDENTITY_Q, Point3, Triangle};
use crate::schema::Location;

fn grid(columns: u32, rows: u32, spacing_x: f64, spacing_y: f64) -> ZeroPointSystem {
    ZeroPointSystem { pattern: Pattern::Studs { columns, rows, spacing_x, spacing_y }, turns: 1, ..ZeroPointSystem::stud_and_key() }
}

fn refused(s: &ZeroPointSystem, says: &str) {
    let why = s.check().expect_err(says);
    assert!(why.contains(says), "{why:?} should say {says:?}");
}

#[test]
fn a_bad_figure_is_refused_by_name() {
    let one = ZeroPointSystem::stud_and_key();
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e9] {
        refused(&ZeroPointSystem { stud_diameter: bad, ..one }, "stud diameter");
        refused(&ZeroPointSystem { clamping_height: bad, ..one }, "clamping height");
        refused(&grid(2, 1, bad, 100.0), "stud spacing in X");
        refused(&grid(1, 2, 100.0, bad), "stud spacing in Y");
        refused(&ZeroPointSystem { body: Some(SystemBody { round: true, size: bad, height: 10.0 }), ..one }, "body size");
        refused(&ZeroPointSystem { body: Some(SystemBody { round: true, size: 80.0, height: bad }), ..one }, "body height");
    }
    refused(&ZeroPointSystem { turns: 0, ..one }, "permitted turns");
    refused(&ZeroPointSystem { turns: 361, ..one }, "permitted turns");
    assert!(ZeroPointSystem { turns: 72, ..one }.check().is_ok(), "a key at each 5 degrees");
    refused(&grid(1, 1, 100.0, 100.0), "two studs or more");
    refused(&grid(0, 2, 100.0, 100.0), "1 to 8 studs");
    refused(&grid(u32::MAX, 9, 100.0, 100.0), "1 to 8 studs");
    refused(&grid(2, 1, 20.0, 100.0), "more than the stud diameter");
    assert!(grid(2, 1, 100.0, 0.0).check().is_ok(), "the spacing along a side of one stud says nothing");
}

/// A stud grid permits only the turns that bring it onto itself: a quarter
/// turn of two studs would miss the receiver.
#[test]
fn a_stud_grid_permits_only_its_own_turns() {
    let turns = |s: ZeroPointSystem, t: u32| ZeroPointSystem { turns: t, ..s }.check().is_ok();
    let (row, square, long) = (grid(2, 1, 100.0, 100.0), grid(2, 2, 100.0, 100.0), grid(2, 2, 150.0, 100.0));
    assert_eq!([1, 2, 3, 4].map(|t| turns(row, t)), [true, true, false, false]);
    assert_eq!([1, 2, 3, 4].map(|t| turns(square, t)), [true, true, false, true]);
    assert_eq!([1, 2, 3, 4].map(|t| turns(long, t)), [true, true, false, false]);
}

#[test]
fn the_body_carries_every_stud() {
    let with = |round: bool, size: f64| ZeroPointSystem { body: Some(SystemBody { round, size, height: 30.0 }), ..grid(2, 2, 100.0, 100.0) };
    assert!(with(false, 120.0).check().is_ok(), "the square just holds the studs");
    refused(&with(false, 119.0), "does not carry every stud");
    refused(&with(true, 120.0), "does not carry every stud");
    assert!(with(true, 165.0).check().is_ok());
}

#[test]
fn the_studs_stand_about_the_centre_and_the_first_is_at_the_front_left() {
    let s = ZeroPointSystem { datum: Datum::FirstStud, ..grid(2, 2, 100.0, 60.0) };
    assert_eq!(s.stud_points(), [[-50.0, -30.0], [50.0, -30.0], [-50.0, 30.0], [50.0, 30.0]]);
    assert_eq!(s.datum_point(), [-50.0, -30.0]);
    assert_eq!(ZeroPointSystem { datum: Datum::PatternCentre, ..s }.datum_point(), [0.0, 0.0]);
    assert_eq!(ZeroPointSystem::stud_and_key().stud_points(), [[0.0, 0.0]]);
    assert_eq!(grid(u32::MAX, u32::MAX, 1.0, 1.0).stud_points().len(), 64, "a drawing of a draft stays small");
}

/// Two systems agree by count, spacing (0.05 mm), stud diameter and
/// clamping height; the turns, the datum and the body do not decide.
#[test]
fn two_systems_agree_by_their_figures() {
    let one = ZeroPointSystem::stud_and_key();
    let two = grid(2, 1, 100.0, 100.0);
    let own = ZeroPointSystem { turns: 1, body: Some(SystemBody { round: true, size: 90.0, height: 9.0 }), ..one };
    assert_eq!(one.differs(&own), None);
    assert_eq!(one.differs(&two), Some("pattern"));
    assert_eq!(two.differs(&grid(1, 2, 100.0, 100.0)), Some("pattern"));
    assert_eq!(two.differs(&grid(2, 1, 100.04, 7.0)), None, "within a pin's play; one row has no spacing in Y");
    assert_eq!(two.differs(&grid(2, 1, 100.06, 100.0)), Some("stud spacing"));
    assert_eq!(grid(1, 2, 7.0, 100.0).differs(&grid(1, 2, 7.0, 100.06)), Some("stud spacing"));
    assert_eq!(one.differs(&ZeroPointSystem { stud_diameter: 20.01, ..one }), Some("stud diameter"));
    assert_eq!(one.differs(&ZeroPointSystem { clamping_height: 20.01, ..one }), Some("clamping height"));
    assert_eq!(one.differs(&ZeroPointSystem { clamping_height: f64::NAN, ..one }), Some("clamping height"), "no number agrees with NaN");
}

/// The shipped systems are generic patterns: they pass their law, no two
/// agree, and each name is made of words of geometry only (no maker).
#[test]
fn the_shipped_systems_are_generic_patterns_named_by_their_geometry() {
    let all = shipped();
    for (k, (name, s)) in all.iter().enumerate() {
        s.check().unwrap_or_else(|why| panic!("{name}: {why}"));
        for w in name.to_lowercase().split([' ', ',', '+']).filter(|w| !w.is_empty()) {
            assert!(["one", "two", "four", "stud", "studs", "key", "square"].contains(&w), "{name}: {w} is no word of geometry");
        }
        assert!(all.iter().skip(k + 1).all(|(_, o)| s.differs(o).is_some()), "{name} is there once");
    }
}

fn mesh(name: &str, fits: Option<Fits>) -> fixture_library::FixtureEntry {
    let p = Point3::new;
    fixture_library::FixtureEntry {
        name: name.into(),
        note: None,
        datum: Location { pos: Point3::ZERO, rot: IDENTITY_Q },
        facets: vec![Triangle::new(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0))],
        step_source: None,
        profile: None,
        fits,
    }
}

/// A system and the items that fit it (a figure entry and an own shape)
/// round-trip the file byte for byte; a pallet alone makes it version 2;
/// a bad copy of the figures refuses the file by name.
#[test]
fn systems_and_what_fits_them_round_trip_the_library_file() {
    let own = ZeroPointSystem {
        datum: Datum::FirstStud,
        body: Some(SystemBody { round: false, size: 200.0, height: 35.0 }),
        ..grid(2, 2, 110.5, 90.25)
    };
    let fits = Fits { name: "My plates".into(), system: own };
    let vise = fixture_library::shipped().remove(0);
    let lib = Library {
        fixtures: vec![mesh("Pallet", Some(fits.clone()))],
        items: vec![
            LibraryItem { name: "My plates".into(), note: None, kind: ItemKind::System(own), fits: None },
            LibraryItem { name: "Vise on a pallet".into(), fits: Some(fits), ..vise },
        ],
        ..Library::default()
    };
    let text = library_text(&lib).expect("written");
    let back = parse_library(&text).expect("reads");
    assert_eq!(back, lib);
    assert_eq!(library_text(&back).expect("again"), text, "byte-stable");
    for (from, to, says) in [
        ("\"stud_diameter\":20.0", "\"stud_diameter\":-1.0", "stud diameter"),
        ("\"system\":{", "\"other\":{", "missing field `system`"),
        ("\"shape\":\"studs\"", "\"shape\":\"cone\"", "invalid"),
    ] {
        let why = parse_library(&text.replace(from, to)).expect_err(says);
        assert!(why.contains(says), "{why:?} should say {says:?}");
    }
    let mut bad = lib.items[0].clone();
    bad.fits = lib.items[1].fits.clone();
    assert!(fixture_library::check_item(&bad).expect_err("a system").contains("does not fit another system"));

    // An own shape that fits a system needs version 3 (an older reader
    // would drop the key), and the version 1 file is kept beside it.
    let dir = std::env::temp_dir().join(format!("camcraft-fixlib-system-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = fixture_library::library_path(&dir);
    add_entries(&path, vec![mesh("Jig", None)], false).expect("v1");
    assert!(std::fs::read_to_string(&path).expect("v1").contains("\"version\": 1"));
    add_entries(&path, vec![lib.fixtures[0].clone()], false).expect("v2");
    assert!(std::fs::read_to_string(&path).expect("v3").contains("\"version\": 3"));
    assert!(fixture_library::backup_path(&path).exists(), "the version 1 file is kept");
    assert_eq!(fixture_library::load(&path).expect("reads").len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}
