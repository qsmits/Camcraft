## #4697 - Limit cycle depth at the first wider assembly band

Measure the depth from `Cycle::entry_z` to `Cycle::bottom_z`. The retract
plane includes air, and the stock's global top does not locate this hole.
Use the verifier's judged shank and holder bands. Each band's bottom is
measured from the commanded tip. The lowest band wider than the cutter
limits the depth. A band that fits the cutter's kerf or has zero length
does not reduce reach. Equality at the mouth has no penetration.

Keep the existing full-assembly limit when every band fits. Reject an
unreadable depth or tool stack through the same blocking cycle warning.
The full length cannot excuse steel below the mouth. An enclosing holder
cylinder alone would also reject a profiled nose that fits the hole while
its flange stays above the mouth.

Cycle records do not carry a bore radius or a clearance profile up the
hole. Use the cutter radius as the conservative bound. Do not infer extra
clearance from a planar rim or the distant stock boundary. To credit a
wider pre-existing bore later, the verifier needs proof of clearance along
the band path, including any stock above the bore.

### Review fix: the band limit applies only to a cycle that cuts its own bore

Chosen: apply the first-wider-band limit to `Spot`, `Drill`, `Peck` and
`Deep` cycles only. `Tap`, `FloatingTap`, `Bore`, `BackBore`, `Ream` and
`FineBore` keep the full-assembly limit (flute + shank + holder). The
match has no wildcard arm, so a new cycle kind must choose its law.

Why: a drill makes its own bore, and the cutter radius is the only
clearance that the record proves. A tap, bore or ream runs in a hole
that an earlier operation opened, and that hole is wider than the
cutter. The cycle record does not carry the hole diameter. The app
already judges the shank of these tools against the real hole
(`crates/app/src/operation/drill_reach.rs`, `shank_fits`, #84). The
band limit refused the #84 pin `a_tap_past_its_flute_in_an_existing_hole_posts`
(M4 tap, dia. 4.5 shank, 25 mm deep in a dia. 6 hole) with a blocking
`ShankHit`. The two layers disagreed, and the stricter one won.

Dropped: keep the refusal for every kind and retire the #84 behaviour.
That refuses a legal tap in a pre-drilled hole. Also dropped: carry the
hole diameter on the cycle record. That changes the CL record and every
generator, which is larger than this P1 fix. It is the way to judge the
holder of a tap against its hole later.
