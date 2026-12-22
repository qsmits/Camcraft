//! REVIEW PROBE 8024 - removed after the review.
use super::review_direction::{Line2, entity_lines, four_mm_tool, placed_world, replace_drawing};
use super::*;
use camcraft_app::posting;
use camcraft_app::verify::Warning;

const PLUS: [Line2; 2] = [((-5.0, -20.0), (25.0, -20.0)), ((10.0, -35.0), (10.0, -5.0))];
const END_TO_END: [Line2; 2] = [((-5.0, 10.0), (15.0, 10.0)), ((25.0, 10.0), (45.0, 10.0))];

fn cut(tag: &str, lines: &[Line2], sided: &[(Line2, ChainSide)], lead: Lead) -> String {
    let (dir, world, mut history, _) = placed_world(tag, &[(0.0, 0.0), (40.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(lines));
    let (_, profile) = sketch::find(&world, "edge").expect("profile");
    let chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
    let side_of = |chain: ChainId| {
        let shown = operation::chains_of(&world, &operation_for("edge", chain, TOOL, stock_contour_params()));
        sided.iter().find(|((a, b), _)| [a, b].iter().all(|q| shown[0].iter().any(|p| (p.x - q.0).hypot(p.y - q.1) < 1e-6))).map(|(_, s)| *s)
    };
    let rows: Vec<_> = chains.iter().filter_map(|chain| side_of(*chain).map(|s| (chain, s)))
        .map(|(chain, s)| ChainOverride { entity: "edge".into(), chain: *chain, side: Some(s), reverse: false })
        .collect();
    let nrows = rows.len();
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, lead: l, .. } = &mut params {
        *chain_overrides = rows;
        *l = lead;
    }
    let src = SrcRef::Selection(chains.iter()
        .map(|chain| GeoSel { entity: "edge".into(), feature: FeatureSel::SketchChain(*chain) }).collect());
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, src, params), "create");
    let gen = GenerateOperation::new(&world, "Cut");
    let mut out = format!("PROBE8024 {tag}: chains={} sided_rows={} ", chains.len(), nrows);
    match gen {
        Err(e) => out.push_str(&format!("generate-cmd refused: {e}")),
        Ok(g) => {
            history.execute(&world, g);
            let entity = model::find_by_name(&world, "Cut").expect("operation");
            match model::toolpath_of(&world, &entity) {
                None => out.push_str("no cached toolpath"),
                Some(cached) => {
                    let crossed: Vec<_> = cached.warnings.iter()
                        .filter_map(|w| if let Warning::Crossing { moves } = w { Some(*moves) } else { None }).collect();
                    let post = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| e.to_string());
                    let nfeed = cached.path.moves.iter().filter(|m| m.kind == MoveKind::Feed).count();
                    out.push_str(&format!("feeds={nfeed} crossing={crossed:?} post={post:?}"));
                }
            }
        }
    }
    // Direct generate too, to see a refusal text.
    let entity = model::find_by_name(&world, "Cut").expect("operation");
    let op = model::operation_of(&world, &entity).expect("op");
    match operation::generate(&world, &op, "probe") {
        Err(e) => out.push_str(&format!(" | direct: REFUSED {e}")),
        Ok((_, w)) => out.push_str(&format!(" | direct: OK crossing_warns={}", w.iter().filter(|x| matches!(x, Warning::Crossing { .. })).count())),
    }
    let _ = std::fs::remove_dir_all(dir);
    eprintln!("{out}");
    out
}

#[test]
fn probe_8024_sketch_matrix() {
    use ChainSide::{Left, Right};
    let h = PLUS[0];
    let v = PLUS[1];
    cut("p01-plus-unset", &PLUS, &[], Lead::None);
    cut("p02-plus-LL", &PLUS, &[(h, Left), (v, Left)], Lead::None);
    cut("p03-plus-RR", &PLUS, &[(h, Right), (v, Right)], Lead::None);
    cut("p04-plus-LR", &PLUS, &[(h, Left), (v, Right)], Lead::None);
    cut("p05-plus-hL-vNone", &PLUS, &[(h, Left)], Lead::None);
    cut("p06-plus-hR-vNone", &PLUS, &[(h, Right)], Lead::None);
    cut("p07-plus-hNone-vL", &PLUS, &[(v, Left)], Lead::None);
    cut("p08-e2e-LL-arc8", &END_TO_END, &[(END_TO_END[0], Left), (END_TO_END[1], Left)], Lead::Arc { radius: 8.0 });
    cut("p09-e2e-RR-arc8", &END_TO_END, &[(END_TO_END[0], Right), (END_TO_END[1], Right)], Lead::Arc { radius: 8.0 });
    cut("p10-e2e-LL-arc2", &END_TO_END, &[(END_TO_END[0], Left), (END_TO_END[1], Left)], Lead::Arc { radius: 2.0 });
    let mixed = [PLUS[0], END_TO_END[0], END_TO_END[1]];
    cut("p11-e2eLL-arc8-plus-centreline", &mixed, &[(END_TO_END[0], Left), (END_TO_END[1], Left)], Lead::Arc { radius: 8.0 });
    let lead_over = [((10.0, 16.0), (40.0, 16.0)), END_TO_END[0]];
    cut("p12-sided-lead-over-centreline", &lead_over, &[(END_TO_END[0], Left)], Lead::Arc { radius: 8.0 });
    let c = [(-5.0, 10.0), (15.0, 10.0), (15.0, 30.0), (-5.0, 30.0)];
    let ring = [PLUS[0], PLUS[1], (c[0], c[1]), (c[1], c[2]), (c[2], c[3]), (c[3], c[0])];
    cut("p13-plus-unset-beside-ring", &ring, &[], Lead::None);
    // A centre-line that crosses a closed ring's pass.
    let ring2 = [((5.0, 0.0), (5.0, 40.0)), (c[0], c[1]), (c[1], c[2]), (c[2], c[3]), (c[3], c[0])];
    cut("p14-centreline-through-ring", &ring2, &[], Lead::None);
    let three = [PLUS[0], PLUS[1], ((-5.0, 10.0), (35.0, 10.0))];
    cut("p15-plus-unset-far-sided-L", &three, &[(three[2], Left)], Lead::None);
}
