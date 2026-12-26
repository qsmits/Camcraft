## #9043 - The chord law of a stay-down arc reads the real first level

**Decided:** `contour_way_cut::way_cut` lets a feed pass without a proof only down to the first level that the path can have. The new `ContourParams::first_cut_z` gives that level: Top Z with stock carried over it, else one stepdown under Top Z. It calls `levels::stock_over`, the test that the level list uses.

**Why:** The old test allowed the carried stock plus one stepdown under the top of the stock. That is always one stepdown under Top Z. With carried stock the levels start at Top Z, so the second level passed too. Its feed back to the arc cut the carried stock plus one stepdown (9 mm at a stepdown of 4 mm), and no note named it.

**Also decided (review of PR #9064):** A feed also passes without a proof where the raw stock is at most one stepdown over it (`ContourParams::raw_stock_top`). With tabs or equal steps the second level can be this near to the top of the carried stock, and its arc was correct.

**Considered and dropped:**

- Keep the arc of the old rule in the V shape of that review (D6, stepdown 4 mm, levels 36.5, 32.5, 31.5 and 30.5). Its chord leaves the rounded ring and meets a strip 0.125 mm wide that no level cut. The feed cuts that strip to the top of the carried stock, which is more than one stepdown. The named plunge at the seam stays.

- A change of `contour_pass_floor::cut_above`, which has the same error: PR #8601 (#8596) fixes it and is open. A second change of that line makes a conflict. After that merge, `cut_above` can call `first_cut_z`, so that one function has the rule.
- The top of the carried material (`material_top`) as the test: the level list does not read it. A path with only that value starts one stepdown under Top Z.

**Stamp:** A saved Auto or Keep down contour with the arc as its transition reads Stale one time (`stamp_9043`), the scope of `stamp_8795`. This also marks a contour without carried stock, because the carried stock is not a parameter of the operation.

**Cost to change later:** One function, one condition and one scoped salt. No stored field, no project format and no parameter changes.
