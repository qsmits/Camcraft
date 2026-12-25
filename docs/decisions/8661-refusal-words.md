## #8661 - A refused post gives its reason without the words of the gate and the engine

**Decided.** One function, `post_refusal::words::shop_text`, gives the words for each
place of the window that shows a refused or warned post. "post blocked", the count of
the warnings, the advice for MCP clients and the place and call stack of a script error
go. The raw text stays in MCP, scripts, the log and the folded "Gate report".

- **The mark "[script message]" stays** (#8383): it says that a text is not CamCraft's
  own. What stands after the first mark is not touched.
- **Nothing of CamCraft's own finding goes** (review of PR #8673). CamCraft's own part ends
  at the first script mark. The head is read at the start only. A script error is read only
  where the own part ends with "post engine: post script: ", and the name before it stays.
  The count is taken away in its exact form and place only; where two places can be the
  count, or the list is shorter than the number, all stays. So a name or a message with the
  gate's words can leave some of those words on the screen, but takes no finding away.
- **Dropped:** to change the text at its source. MCP clients and scripts read it, and the
  count and the head are of use there.

**Cost to change later:** one function and its table test.
