## #4422 - Rotary posting without a setup

The shipped microARC machine names Tormach PathPilot. A new document still
selects the default Fanuc post until the user chooses another post. The
example's setup selected PathPilot, which expresses the underside pose with A.
Removing the setup and its selection used Fanuc, which refused the B word.
On the baseline, the full example stopped earlier in Rotary Offset generation.
The reproduction kept the example's model and Rotary Parallel operation. With
this input, Fanuc reached posting and refused the B word.

Keep the refusal and name both the default post and the post in the machine
file. A document can keep PathPilot with
`cam.call("select_post", { post: "Tormach PathPilot" })`. For a single run, use
`cam.post({ to: "wrapped.nc", cps: "Tormach PathPilot" })`.

We considered selecting the machine's post on mount or re-expressing the pose
in Fanuc. The existing workflow keeps post selection explicit. Fanuc writes the
stream's rotary letters and uses a different controller mode from PathPilot.
Changing either rule later requires separate compatibility and controller evidence.
