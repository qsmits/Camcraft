## #4984 - Rotary Parallel Bottom pin reads the touch point

**What was decided.** The test `rotary_parallel_generates_radial_axes_and_verifies_clean`
checks the model point nearest the ball centre for each cut. Its touch height
must be at least z -4.1, the Bottom of -4.0 minus the tolerance of 0.1 mm.

**Why.** #4866 (#4686) holds half B to the Bottom by the model point nearest
the ball centre. The test measured the posed tip instead. The failing move
has a tip at z -4.1843 and a nearest model point at z -4.09995, about -4.10.
The touch point is inside the limit by about 0.00005 mm. On the taper, the
surface normal differs from the radial axis. A facet sag does not bound the
tip-to-touch height difference. The assertion must measure the touch point.
The verify verdict of the test stays clean.

**Dropped.**
- A change of the generator. The current touch height satisfies the limit.
- A tip bound with a facet sag allowance. This proxy can accept a touch point
  under the limit and reject a legal pose.
- A bound only for half B. The shared loop checks the touch limit for each cut.

**Cost to change later.** A different tool shape needs its own touch-point
calculation. This pin uses the radius 3 ball in this test.
