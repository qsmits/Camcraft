## #7910 - Detect the holes the selected tool makes

**Decision.** Apply a 0.02 mm tolerance to the difference between two
diameters. This absorbs small changes from fitting a circle to tessellated
STEP surfaces. The existing 0.05 mm recognition group can contain distinct
sizes, so check each opening. The tolerance supplies no stock allowance
and changes no generation or verification limit.

A drill matches a plain opening at its own diameter. For a recognized
modeled thread, use the record at the opening in this setup and the tap
drill of its thread table row. For a plain hole, show the possible threads
whose tap drill or basic minor diameter matches. A plain hole stays
identified by its diameter. If several threads are possible, list them
and avoid guessing a different drill. Taps match nominal size and pitch.
A thread mill must enter the opening and support the pitch. Reamers and
boring bars use finished size. A milling cutter in an interpolated Bore
can reach several diameters, subject to the existing ring and floor checks.

A new Drill starts with the most numerous remaining size. Take a unique
matching document drill, or a unique shipped drill when the document has
none. For automatic selection the shipped candidates are standard
`DR-` drills. Both rows of a size are DIN 338 jobber drills with the same
flute (75 mm at 8 mm). `DR-` leaves a grip in the holder, `DRJ-` counts the
whole shank as free, so its holder stands farther off than a real one can.
Leave `DRJ-` to an explicit choice. All matching
document drills count, regardless of length. Add the tool and the operation
in one history step. Keep explicit
MCP tool choices. Detect uses the selected tool on the part, including
openings that have an operation. A miss shows the available sizes and
leaves the list alone. Picking a size or All holes, adding or removing a
hole, and supplying a list explicitly claim the list. Tool changes may
replace only an automatic proposal. Older files keep their own lists.

A hole with a drawn thread whose wall the drill would cut into is not
proposed to a Drill, and Detect by tool leaves it out. The judge is the
solid law of Generate with its rule for a tap drill under a Tap or Thread
on the same hole (#6125), read for one stroke down the hole. The size stays
as a button, and when nothing else is left the page says what to do: add a
Tap, then the drill is allowed, or use Thread. With a Tap there, a new
Drill in the window takes the tap drill and stands before the Tap, in the
same history step. Over MCP a new operation goes to the end of the
program, so a tapped size stays with its Tap there.

**Why.** Repeating every hole can put the wrong tool into a smaller hole.
Diameter alone misses threads whose modeled minor differs from the tap
drill. Silently falling back to every size would hide both errors. Keep
the explicit All holes action for deliberate work such as pilot drilling.
Use the same filter in MCP when a tool is specified. Existing calls
without it keep their meaning.

Recognition depends on immutable model facets, the B-rep face table and
the effective placement in the setup. A worker computes a cold result.
Tool changes and still frames reuse that result. The page and the view
read the operation's own selection.

**Cost of changing later.** A tighter window or a different thread table
changes future proposals, size buttons and filtered MCP replies. Changing
ownership would require a compatibility rule for saved lists and tests for
pick, edit, reopen and undo.
