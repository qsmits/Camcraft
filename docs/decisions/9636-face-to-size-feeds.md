## #9636 - a face to size takes the feeds of its tool when nobody gives one

**Decided.** `FaceToSizeSpec` states a feed or none. The command fills in what is
missing, when it makes the Face: the feed of the tool from the row in force for
the material of the stock (the new box included), and a quarter of it to plunge.
The Stock page and MCP `face_to_size` give only what the user or the agent gave.

- A feed that is given stays, also one above the tool.
- A plunge feed that is missing is a quarter of the lower of two feeds: that of the
  tool and the one that is given.
- A plunge feed that nobody gave is rounded down to a whole mm/min. It is at least 1,
  because a post can write less as F0, and never above the cutting feed.
- On the page a number that the user types counts as given, also when it is the one
  that the page shows.
- A feed that nobody gave is never above the start values 1200 and 300 of before. A
  tool that states more keeps them: this repair only lowers a feed.
- The page shows the feeds that the command will use. A typed one stays when the
  user chooses another tool, and the other one follows.
- A tool that states no usable feed: the command asks for the feed. It does not
  make one up.
- The recorded request `face_to_size` has the two feeds as a number or `null`.
  Both keys stay required, so each older request reads as before.

**Why.** The page and the tool filled in 1200 and 300. For a mill with S4000 F400
that is three times its feed, and the command could not see that nobody gave it.

**Dropped.** A start value for the depth per pass and the stepover from the tool:
MCP asks for both, and the page shows them before the user adds the Face.

**Cost to change later.** The rule is one function, `face_to_size_feeds`.
