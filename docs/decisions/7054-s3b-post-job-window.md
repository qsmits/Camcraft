## #7054 - S3b: the window posts on a job, with a progress card

Slice S3b of part 2 (the post job). The window's Post uses the job of S3a.

**What was decided**

- `State::post` is the one door of each press (the Post dialog, a file, a
  folder). It sends the post to a worker, or runs it in the window when the
  job cannot take it. When the job could not take it for a cause, the
  status line ends with "the post ran in the window: <cause>". The
  document copy omits the session planner choice. A world with
  `PlannerChoice` uses the window because stock simulation and the
  kept-path checks still read that choice.
- Background posting is off by default and on in the app, as background
  generation is. Headless runs and tests see the file at once.
- A checked post is written on the window's thread, only if the document
  is still the one of the press. Two compares must agree: the cheap stamp
  (history id, top, length, document version, session planner choice) and
  the `DocumentPrint`. A queued window post also compares the planner
  choice before it runs. The print already covers the machines and
  operations that supply the Checks rows.
- The compare comes before every answer, also before a refusal and before
  the post in the window that follows a failed copy. An answer about an
  older document is never shown as one about this document.
- A stale post is a standing refusal (the toast and the Issues row), not
  only a status line: the user must not think that the file is there.
- The Post dialog closes while its post is checked, so that the window is
  free. A refusal brings the same dialog back with "Post refused", as the
  post in the window keeps it open. A stale refusal restores the draft too. Cancel closes it.
- A second Post drops the first and waits until its worker has ended (a
  queue of one). It keeps the document of its own press and compares it
  when it starts.
- The card and Jobs row use kit text and Cancel controls. The filename gets
  the width left by the stage and Cancel. S5 will add a measured meter.
- The result code of the program post moved from `state.rs` to
  `post_job/land.rs` without a change of its words, so that the window and
  the job end in the same code.

**What was dropped**

- A cancel flag on the worker: nothing reads it before S5. A cancelled
  check runs to its end with no listener.
- A lock of the document during the job: the compare is the guard.

**Cost to change later**

Low. S5 adds the stages to the card and a stop point to the worker.


## Input and result order

- A frame keeps a new result available for the next input frame. It lands
  after egui handles Cancel. A primary press on the visible Cancel button
  cancels immediately, so publication cannot happen while the user is
  waiting to release the button. Accepted Quit retires the queued press
  and running check, including the unsaved-changes confirmation path.
- Window fallbacks wait for the cancelled worker through the same single
  queue. Live MCP posting refuses with the active destination while that
  worker runs or stops.
- Main at `6683b180b` posts a valid existing cache during generation. The
  worker path keeps that rule, and a generation that lands before the post
  invalidates the older post.

### Landing without redraws

The native event loop arms a 75 ms watchdog when a Post command is pending or a post is active, waiting,
or stopping. When drawing has stalled, the watchdog routes pending Cancel and
Quit input, including Space or Enter on a focused Cancel button, drains window commands, and uses the same two-step landing as a
draw. It disarms after the last post settles, including on platforms that send
no occlusion notification. Continued drawing keeps the original landing path.

On main, generation and import completions are both polled by the draw's action
drain, so they can also wait for a redraw. This change only services post jobs.

The frame and the native timer both apply the planner preference before
they drain window commands. When a project opens, the window applies the
preference to its new world. A post waits while a system file dialog is
open and can land when the dialog closes.
