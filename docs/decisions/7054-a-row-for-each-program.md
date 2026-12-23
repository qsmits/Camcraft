## #7054 - A Browser row for each posted program (flow slice 46)

**Decided.** After a post the Browser has one row for each file that was
written, after the last setup that the file holds, with its setups and post
under the name. Each row has its own word. "Out of date": an input of its own
setups moved (`app::program_print`, a quick test), or a post now writes another
text or is refused. "Posted": the document is the one of the post, or a post of
this very document gives the same text. That post runs in the background with
nothing written, 1.5 seconds after the last change, on a copy of the document.
"Not checked": the document moved and nobody compared the text yet. The quick
test alone never says "Posted": an input that it does not know would leave an old
program at the machine. The machine file and
the post script of a program are looked at about once a second: a change outside
CamCraft moves no document, and it makes the program out of date until the next
post. A click shows that
program on the Program page and in the G-code window.

**In memory only.** A New or an Open drops the programs, as before.

**One file for each operation** keeps one row, the first file: a row for each
operation would repeat the list of operations.

**Cost to change later.** Low: view state, no file key.
