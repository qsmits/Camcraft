## #2238 - Reuse the operation page's warning details

The operation page keeps the warning lines, path notes and camera targets together on the UI state. The operation name and the existing Checks input key select the reading. The generation progress and current status still come from the live page.

The same moves can acquire different warnings during a recheck. A key made from the path signature and warning count would miss that change. Rebuilding the lines on every paint also repeated the warning fold while Details was closed.

This costs a rebuild on some unrelated document edits. Narrowing the key later would require tracking every input of the live first traverse, path notes and fixture messages separately. Verification and posting continue to read the document directly.
