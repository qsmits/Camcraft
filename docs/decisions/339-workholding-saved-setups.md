## #339 - Saved set-ups in the Workholding library

**Decided (workholding slice 42e).** A set-up is a vise, optionally the
parallels in it, and the stock's seat (the stock's top over the jaws). It
holds no stock size. When it is added, the jaw opening follows the new
stock and the parallels take the height that keeps the seat.

- Why: the owner question Q5 is not answered yet; this is its
  recommendation ("follow the new stock, keep the seat"). Changing it
  later means storing the opening and the parallels' height as typed
  values and reading them at the add.
- The first form holds a vise and parallels only. A plate or pallet under
  the vise, a stock stop and a zero point wait for the owner's answers
  (slices 42f to 42i).
- The add is one BatchCommand of the commands the dialogs use (InsertVise
  fitted, then InsertAccessory under the stock in that vise): one undo
  step, and a refusal of either step refuses the whole set-up by name.
