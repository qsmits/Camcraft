## #7889 - The hover of the simulation timeline

**Decided.**
- With the pointer on an operation's part of the timeline, a tip names the operation and says "Time 02:01, from 01:02 to 03:03". The tip of an operation's name under the bar has the same time line after "Go to the start of ...". Each line of a tip stays whole, so the two-line tip opens under the bar, clear of the total.
- The numbers are the timeline's own spans, which end at the total on the card. The spans meet, so every second of the total is in one operation. A dwell is in its own operation. The rapid between two operations is in the operation that it goes to (the rule of #2608).
- A tool change, a program pause and a change of setup have no time on the timeline. They are in no operation's time and not in the total.
- The time shown is the difference of the two clock readings (end less start, each in whole seconds). The times in the tips thus add up to the total on the card to the second. A time that reads as zero seconds says "under 00:01".
- An operation narrower than 8 points is found around its middle, and the nearest middle wins. Its neighbours give up at most 4 points on each side.
- An operation that runs more than once says "(run 1 of 2)", and each run has its own time.
- On a tool change mark (#7968) the same tip also has the change ("Tool change to T2 EM-0300-2FL at 01:02"). One tip shows at a time, so the operation's tip would hide the mark's own. That tip has three lines and opens over the bar; in a 1000-point window it covers a part of the total while it shows.
- The tip shows while the stock removal is calculated too: only the seek is held then.

**Where it is decided.** `crates/ui/src/egui_app/playback_card/hover.rs`.

**Why.** The reporter sees the total and the ends of the chapters, and cannot read the time of one operation.

**Dropped.**
- Each time rounded alone. Three operations of 1.9 s would read 1 + 1 + 1 seconds under a total of 5.
- The estimate of the tool list and the operation page (#6108). It reads one stated rapid rate and adds 20 s for each tool change; the timeline reads the machine's own rates. The two do not add up to the same total. One model for both is #5760.
- A tool-change allowance on the timeline. It would change the total and the playback, which is #5760 too.
- The time painted in each segment. A narrow segment has no room for it.

**Cost to change.** `hover::run_time` holds the rounding, `hover::run_at` the pointer rule and `hover::time_line` the words, each in one place.
