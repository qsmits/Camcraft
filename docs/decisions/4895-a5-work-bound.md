## #4895 - Step a5: the stock-query work bound (fix of the precheck of #7495)

**Finding.** `width` reads each open part of the diameter in pieces of at
most `delta = step x PLAN_TOL / 4`. `LimitInput::new` accepts any positive
finite step, and `LIMIT_TOO_LONG` counts the places only. A valid step of
1e-12 on a tool of radius 4 gives `delta` of about 1.25e-14, so one read made
up to 1e9 stock queries (the clamp of the piece count): a stall on valid
input (Prime Directive). Confirmed: the new law `load_limit_work` is red on
the code without the check (4,000,000 queries passed, the test counter stops
it).

**Decided.**

- The queries of the whole check are counted before the first one is made
  (`width::queries`, from the cut discs of each place only: one query at the
  start of each open part and one per piece), summed as a float, and refused
  by name above `MAX_LIMIT_READS`: `LIMIT_TOO_MUCH_STOCK` (stage Load, no
  place). The same number, 4,000,000, bounds the reads and the queries; no
  new number. `width` and `queries` share `open_pieces`, so the count is the
  count of the loop, not an estimate. The 1e9 clamp stays as a second guard.
- No existing a5 law input is refused, and no reading changes.

**Dropped.**

- A per-read estimate `places x 2r / delta`: it counts the cleared part of
  the diameter too and would refuse valid long jobs that the reading makes.
- A separate larger bound for the queries: a new number.
- A lower bound of the step in `LimitInput::new`: no design names one.

**Waits for the maintainer.** Nothing is new. Whether 4,000,000 queries is
the right size for the queries (it is the reads bound reused) is open.
