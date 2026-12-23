## #4583 - Keep sheet actions on the selected edge (Part turn 3)

Carry the action position through the same in-plane transform as a path
pick for plasma, laser and waterjet. Keep the feed factor, length, torch
lock and signal on that action. A point on a symmetric outline can still
be close to an edge after a turn, so proximity alone cannot identify the
chosen edge. Refuse a turn that needs a missing height. Keep the existing
refusals for individual tabs, overrides and suppressions. Supporting those
later would also require proving which generated tab an override addresses.

Use the existing locked version of syn as a test dependency to walk the
Rust declarations from every operation variant. Default values and saved
JSON can omit optional fields and empty lists. Parsing declarations adds
work to the test and requires maintaining the type walk when representation
changes. It adds no parser to the running application.
