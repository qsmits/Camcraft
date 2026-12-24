## #8630 - The active document always has its tab

**Decided.** In a narrow window the tab of the active document comes first and is cut
to the room there is. The tabs of its neighbours take what is left. Before, a tab that
did not fit was left out, also the active one, and a neighbour with a shorter name took
its place.

- **Why cut, not a shorter name:** a lone tab is cut to its room already; the path stays
  in the hover text.
- **Dropped:** a least width for the bar. The bar has other controls with their own needs.

**Cost to change later:** one function, `tab_plan`.
