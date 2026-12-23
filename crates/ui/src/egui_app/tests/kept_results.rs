//! Gate map: covers ui::height_memo, ui::operations.
//! Provenance: CamCraft's stock carry and height display.
use camcraft_app::commands::{Command, ImportModel, SetStock};
use camcraft_app::operation::{self, OpType};
use super::*;

fn run(st: &mut State, cmd: impl Command + 'static) {
    st.history.execute(&st.world, cmd);
}

/// Setup3 takes over what Setup2 left of the block of Setup1. A change of Setup2
/// alone moves the stock top of Setup3, or takes its stock away: the height and its
/// note follow. `height_memo` has a key of its own, so it is compared by itself.
#[test]
fn a_height_follows_a_change_of_the_setup_in_the_middle_of_a_carry() {
    use camcraft_app::commands::{ActivateSetup, CreateSetup, SetSetupMachine, SetSetupRelative, SetSetupStockSource};
    use camcraft_app::geometry::{Point3, cube};
    use camcraft_app::operation::HeightReference;
    use camcraft_app::schema::Location;
    use camcraft_app::setup_stock::StockSource;
    use camcraft_app::stock::StockShape;

    let job = || {
        let mut st = ShellUi::blank().state;
        let part = ImportModel::from_mesh("part", cube(Point3::new(-25.0, -25.0, 0.0), Point3::new(25.0, 25.0, 15.0)));
        run(&mut st, part);
        let block = |st: &mut State, dz: f64| {
            let cmd = SetStock::new(&st.world, StockShape::Box { dx: 60.0, dy: 60.0, dz }, Location::default()).expect("stock");
            run(st, cmd);
        };
        block(&mut st, 20.0);
        for (name, from) in [("Setup1", None), ("Setup2", Some("Setup1")), ("Setup3", Some("Setup2"))] {
            let cmd = CreateSetup::new(&st.world, Some(name), from).expect(name);
            run(&mut st, cmd);
        }
        for name in ["Setup2", "Setup3"] {
            let cmd = SetSetupStockSource::new(&st.world, name, StockSource::FromPrevious).expect(name);
            run(&mut st, cmd);
        }
        // The copies of Setup2 and Setup3 stay 20 high, the block is 19.
        let first = ActivateSetup::new(&st.world, Some("Setup1")).expect("Setup1");
        run(&mut st, first);
        block(&mut st, 19.0);
        st
    };
    let ctx = Some("Setup3");
    let top = Height { reference: HeightReference::TopOfStock, offset: 0.0 };
    let mut params = operation::seed_params(OpType::Drill.ordinal());
    if let OpParams::Drill { top_z, .. } = &mut params {
        *top_z = top;
    }
    let compare = |st: &State, what: &str| {
        let kept = crate::height_memo::height(&st.world, ctx, Some(&SrcRef::Stock), None, top).ok();
        let fresh = operation::resolve_height(&st.world, ctx, Some(&SrcRef::Stock), top);
        assert_eq!(kept, fresh, "{what}: the height");
        let note = crate::height_memo::unresolved_note(&st.world, ctx, Some(&SrcRef::Stock), &params);
        let missing = operation::resolve_params(&st.world, ctx, Some(&SrcRef::Stock), &params).is_err();
        assert_eq!(note.is_some(), missing, "{what}: the note {note:?}");
        fresh
    };
    let mut wrong = Vec::new();
    for what in ["its own stock", "a turn that cannot be carried", "a lathe"] {
        let mut st = job();
        let before = compare(&st, "before");
        assert_eq!(before, Some(19.0));
        match what {
            "its own stock" => {
                let cmd = SetSetupStockSource::new(&st.world, "Setup2", StockSource::Own).expect(what);
                run(&mut st, cmd);
            }
            "a lathe" => {
                let cmd = SetSetupMachine::builtin(&st.world, "Setup2", "Lathe").expect(what);
                run(&mut st, cmd);
            }
            _ => {
                let cmd = SetSetupRelative::link(&st.world, "Setup2", "Setup1", [30.0, 0.0, 0.0]).expect(what);
                run(&mut st, cmd);
            }
        }
        assert_ne!(operation::resolve_height(&st.world, ctx, Some(&SrcRef::Stock), top), before, "{what} changes the height");
        // Every case is told, not only the first one.
        if let Err(why) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| compare(&st, what))) {
            wrong.push(why.downcast_ref::<String>().cloned().unwrap_or_default());
            continue;
        }
        assert!(st.history.undo(&st.world));
        assert_eq!(compare(&st, "undone"), before);
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
