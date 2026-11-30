## #4692 - Preserve clearance between canned-cycle holes

Use the #994 hop rule in Mach3 and grblHAL. Return each hole to R with
`G99`. Cancel the cycle before writing the stream's hop, traverse, or
exit. If a cycle arrives away from its hole with no approach move,
position at the section's `RetractPlane` or refuse if it is absent.

Keeping `G98` would depend on the Z where the control started the group.
That Z can be the R plane. Expanding every cycle into plain moves would
change cycle behavior. This change keeps the existing cycle kinds and
word formatting. A future change to the return strategy must still pass
the cycle hop readback and the recorded post goldens.
