//! The marks of a stock, the source of a zero and the start holes move the
//! revision that the window's kept answers are read by, also when no command of
//! the history wrote them.
//! Provenance: CamCraft's frame cost rule (#2238).

use crate::model;
use crate::operation::display_revision;
use crate::schema::{CopiedStock, GeomPrint, ProposedStock, StockSourceOnly, ZeroSource};
use crate::setup_start_holes::SetupStartHoles;
use crate::world::new_world;

#[test]
fn each_mark_moves_the_revision_when_it_comes_and_when_it_goes() {
    let world = new_world();
    let e = model::spawn(&world, "Mark");
    let _ = display_revision(&world);
    let moved = |what: &str, write: &dyn Fn()| {
        let before = display_revision(&world);
        write();
        assert_ne!(display_revision(&world), before, "{what}");
    };
    let v = || e.entity_view(&world);
    moved("a copied stock", &|| { v().add(CopiedStock); });
    moved("no longer a copy", &|| { v().remove(world.component::<CopiedStock>()); });
    moved("a proposed stock", &|| { v().add(ProposedStock); });
    moved("a stated stock", &|| { v().remove(world.component::<ProposedStock>()); });
    moved("raw stock only", &|| {
        v().set(StockSourceOnly { source: "part".into(), print: GeomPrint { facets: 12, hash: [1, 2] }, incoming_stock_print: None });
    });
    moved("no raw stock", &|| { v().remove(world.component::<StockSourceOnly>()); });
    moved("a zero on the stock", &|| { v().set(ZeroSource { stock: true, signature: None }); });
    moved("a zero without a source", &|| { v().remove(world.component::<ZeroSource>()); });
    moved("a start hole", &|| { v().set(SetupStartHoles::default()); });
    moved("no start hole", &|| { v().remove(world.component::<SetupStartHoles>()); });
}
