t() { cargo test -p camcraft-app --test files_c f0_carried_vise_seat 2>&1 | grep -E '^test .*FAILED|^test result|^error' ; }
m() {
  cp "$2" target/8305-mut.bak; sed -i "$3" "$2"
  if cmp -s "$2" target/8305-mut.bak; then echo "MUT $1: NOT APPLIED"; else echo "MUT $1:"; t; fi
  cp target/8305-mut.bak "$2"; touch "$2"
}
A=crates/app/src
mkdir -p target
m film $A/held_stock_piece.rs 's/hi.is_finite() \&\& hi - lo > TOL/hi.is_finite() \&\& hi - lo >= 0.0/'
m band-fit $A/vise_grip.rs 's/h.faces(\&plan, (low, low + jaw_reach(p))/h.faces(\&plan, ALL/'
m tips $A/vise_grip.rs 's/    if h.steady(seat, \&feet) {/    if true {/'
m rails $A/vise_grip.rs 's/if (a - b).abs() > TOL/if false/'
m lift-band $A/vise_grip.rs 's/(all.min.z, all.max.z - above)/(all.min.z, all.max.z)/'
m stale $A/held_stock.rs 's/status_of(world, e) != OpStatus::Ok)/status_of(world, e) != OpStatus::Ok \&\& false)/'
m own-ops $A/held_stock.rs 's/(first..end).contains(\&at)/(first..=end).contains(\&at)/'
m pieces $A/held_stock_piece.rs 's/if size.len() < 2 {/if true {/'
m two-parts $A/held_stock_piece.rs 's/Some((other, first)) if \*other != id/Some((other, first)) if *other != id \&\& first.is_empty()/'
m over-two $A/held_stock_piece.rs 's/if total - most > 0.01 \* total/if false/'
m loose-pair $A/seat_check_vise.rs 's/t.over.abs() > TOL || !t.along/!t.along/'
m height $A/seat_check_vise.rs 's/    let up = to - floor;/    let up = (to - floor) * 0.0;/'
m touch $A/seat_check_vise.rs 's/    g.0.abs() <= TOL \&\& g.1.abs() <= TOL/    let _ = g; true/'
m spare-plan $A/seat_check_vise.rs 's/match s.held.faces(\&plan, (s.all.min.z, s.all.max.z), wide)/match s.held.faces(\&plan, (floor, floor + reach), wide)/'
m spare-moves $A/seat_check_vise.rs 's/f.steps.push(Step::Move(o.name.clone(), to));/let _ = (\&o, to);/'
m said $A/seat_check.rs 's/self.setup == now.setup/true/'
m said-num $A/seat_check.rs 's/(a - b).abs() <= 1e-4/(a - b).abs() <= 1e9/'
m hold $A/seat_check.rs 's/Level::Hold => gate.add(.*$/Level::Hold => { let _ = \&op; }/'
m unread $A/seat_check.rs 's/Level::Hold, "fixture_seat_not_known"/Level::Note, "fixture_seat_not_known"/'
m plain $A/seat_check.rs 's/filter(|s| is_plain(\&s.def))/filter(|_| false)/'
m posted $A/seat_check.rs 's/findings(world).iter().filter(|f| mine(f)).map(Finding::text).collect()/{ let _ = mine; Vec::new() }/'
m tilt $A/held_stock_faces.rs 's/up.z > 1.0 - 1e-9/up.z > 0.5/'
m staged $A/commands/seat_fixture.rs 's/if staged {/if false {/'
m chuck $A/seat_check_other.rs 's/    if up.abs() > TOL {/    if false {/'
m plate-fit $A/held_stock.rs 's/    if gap > TOL {/    if false {/'

C=$A/seat_check_carriers.rs
m stack $A/seat_check.rs 's/    out.extend(carriers::stack(\&scene));//'
m other-floors $A/seat_check_vise.rs 's/on, \&floors(s, v))/on, \&[])/'
m jaw-width $A/seat_check_vise.rs 's/p.opening, p.jaw_width, under/p.opening, under/'
m clamp $C 's/Accessory::StrapClamp { .. } => Carry::Never/Accessory::StrapClamp { .. } => Carry::Unknown/'
m touch-top $C 's/filter(|(_, gap)| gap.abs() <= TOL).map/filter(|_| true).map/'
m carrier-foot $C 's/Some(low) => c.tops.push((t, low - top.z))/Some(_) => c.tops.push((t, s.all.min.z - top.z))/'
m mesh-any $C 's/                if steel_under(s, t) {/                if true {/'
m mesh-none $C 's/                if steel_under(s, t) {/                if false {/'
m carrier-none $A/seat_check.rs 's/    out.extend(carriers::judge(\&scene, \&holders));//'
m softjaw $C 's/if height - n.depth > TOL => Carry::Top/if height - n.depth > -1e9 => Carry::Top/'
m nest-floor $C 's/z: z + height - nest.depth/z: z + height/'
m chain $C 's/\&\& c.proven.iter().any(|a| stands_on(a, b)))/\&\& false)/'
m chain-any $C 's/\&\& c.proven.iter().any(|a| stands_on(a, b)))/\&\& s.tagged.iter().any(|a| a.name != b.name \&\& stands_on(a, b)))/'
m lower-said $C 's/        if low.is_empty() {/        if true {/'
m in-vise $C 's/    in_vise(a, b) || (over/    (over/'
m soft-face $A/seat_check_soft.rs 's/jaws.1 -= j.thickness/jaws.1 -= 0.0/'
m soft-up $A/seat_check_soft.rs 's/let up = if up.abs() > TOL { up } else { 0.0 };/let up = up * 0.0;/'
git status --short | head
