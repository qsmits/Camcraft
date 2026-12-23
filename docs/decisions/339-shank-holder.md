## #339 - The shank holder: a part on the end of a shank

**Decided (workholding slice 42k).** A new built-in accessory, "Shank
holder": a block that takes a round shank with a key, the part bolted to the
end of the shank. It is one fixture with the figures of the block, the shank
and the key. Its frame is the centre of the shank's end, so a longer shank
lowers the block and leaves the part. It stands under the middle of the
stock. "Key turn" turns the shank in the block.

- One fixture and not two (the mockup has a row for the block and one for the
  shank): the two always move together, and a length or a turn is then one
  edit that cannot leave them apart. A second length of shank is a copy of
  the library item. Cost to change: the reader splits one fixture in two.
- The key turn turns the part and the stock, because the part is bolted to
  the shank. The block stands. It is one batch: the part's turn, the holder's
  move under the stock, the key. It is refused when the holder does not stand
  under the middle of the stock, because the part would not turn about the
  shank.
- The part's own turn in the Stock group keeps a seated holder under the
  stock, as it keeps a vise closed. The key does not turn then: the part is
  bolted on another way. A holder that the user placed elsewhere stays.
- The key permits 1, 2 or 4 turns. A finer key waits: the part's turn in the
  Stock group knows quarters only.
- It sets no work zero and writes nothing in the program. The zero from the
  holder needs the receiver on the machine and the datum shift in the post
  (slices 42f to 42i, the owner's questions Q2 to Q5). The row and the guide
  say so.
- No new project file version: the accessory key is read leniently (#812), so
  an older build keeps the holder's steel and says that it cannot edit it.
- Not in it: a bolt head over the part, a shank along X or Y, a saved set-up
  with a holder.
- The figures are generic (a 20 mm shank, 60 mm long, in an 80 x 80 x 50
  block), not those of a maker.
- In a setup that takes what the setups before it leave, the seat is the face
  of that machined stock over the shank (`held_stock`, #8305): the floor of a
  pocket there, not the rim beside it. The holder follows the one rule of
  placed steel: a gap over the end of its shank, or steel past the face, holds
  the post until "Seat on the stock". There is no word that lets the part hang:
  it is bolted to the shank. A holder off the middle, at the face, is right. When it is not known (an operation before
  it is not generated), the holder is refused by name and is not seated on the
  raw block. The refusal says only which operation to generate first, and the
  row of a placed holder has the button.
- The same rule in a setup with a stock of its own (a box, a round bar, a
  model), also with no declared setup. Before, only a machined stock was
  judged: "Add bottom" from 2 to 0 left 2 mm of air over the shank and the
  post went out. The face is read from the mesh of the stock over the square
  in the round end, so a lying bar is judged at its lowest line. Dropped: to
  move the holder by itself when the stock changes, because nothing moves
  placed steel but a command of the user.
  - A stock from a model with a hole over the middle: "On the stock" is
    refused by name, and the holder is placed by position. Before, it went to
    the lowest point of the box, at no face.
  - A setup with a holder and no stock holds the post: the seat is not known.
  - How much of the round end is under the part: all of it is right; a part
    of it (an edge, a hole) is a warning with the share in words, and the post
    goes out; an axis beside the part carries nothing and holds the post. A
    bolt hole over the axis is a warning, because the rim round it carries. A
    hole wider than the shank leaves nothing over the end, and holds. The
    share is read at 401 points, so less than 2 in 100 is not said.
  - A vise, a plate or a chuck on a stock of the setup's own is not judged
    here. That is a decision for the rule of #8305.
