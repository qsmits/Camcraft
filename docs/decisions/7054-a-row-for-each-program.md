## #7054 - A Browser row for each posted program (flow slice 46)

**Decided.** After a post the Browser has one row for each file that was
written, after the last setup that the file holds, with its setups and post
under the name. Each row has its own word: a program is "Out of date" when an
input of its own setups moved (`app::program_print`), not when another program
changed, and "Posted" again when the change is undone. A click shows that
program on the Program page and in the G-code window.

**In memory only.** A New or an Open drops the programs, as before.

**One file for each operation** keeps one row, the first file: a row for each
operation would repeat the list of operations.

**Cost to change later.** Low: view state, no file key.
