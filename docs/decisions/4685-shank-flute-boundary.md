## #4685 - Check model faces above the actual flute

Measure the flute, shank and holder from the posted tool tip along the
tool axis. Keep the existing conservative column check. Also check each
finite shank and holder band, including bands no wider than the cutter.
Clip the face to the band's axial span before checking its radial
projection. A face that ends at or below the flute end does not trigger
this added check.

A world-Z cutoff would miss a tilted band below that cutoff. A
whole-face height test could combine radial overlap below the flute with
height above it, and refuse a clear pose. Checking only vertices could
miss a face that crosses a band. The finite-band check reuses the
half-space clip used by posed deburr and keeps those cases distinct.

Removing the column check later would require independent evidence that
the replacement retains its existing conservative verdicts. Changes to
the stock verifier or to how the tool assembly supplies band dimensions
would require separate work.
