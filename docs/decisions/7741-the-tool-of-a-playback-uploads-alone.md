## #7741 - The tool of a playback has its own upload

**Decided.** The running tool is no part of the viewport's document any more. It
has buffers of its own (`View3D::set_tool`) and an identity of its own in the
upload gate. The stock that a setup takes over is converted to the viewport's
vertices once for each measurement, and the gate holds that list.

**Why.** The tool moves on each frame of a playback. As a part of the document it
made each frame encode and upload all models and the stock again, with their
feature edges, and the sheet of a setup on taken-over stock is by far the largest
of them.

**Effect to know.** The tool draws before the models, opaque and with the depth
test. The ambient occlusion of the models stays on during a playback; it went off
before, because the tool's vertices had no value in its list.

**Cost to change later.** Low: view only, no file key.
