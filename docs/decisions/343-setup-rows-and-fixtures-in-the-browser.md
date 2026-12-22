## #343 - The Browser keeps short rows under each setup; fixtures stand only there (owner, 22 Dec: D2 fallback, D39)

**Decided (owner).** Under each setup the Browser has Stock, Work zero,
Tools and Fixtures before the operations; a click opens the matching group
of the setup's page. Tools lists the setup's tools (the document's while no
operation uses one), a click opens the tool. Fixtures lists the setup's
fixtures, which never stand among the Models (D39).

**Why.** The owner's test of 32090f3c85: the document's tools had vanished
from the Browser, and fixtures among the Models read as parts.

**Amends.** Slice 9's tree law ("the groups of the page are not rows") and
#7697 (no tool rows): both by the owner's word.

**Cost to change later.** Small: one module of rows (`browser_setup_props`).
