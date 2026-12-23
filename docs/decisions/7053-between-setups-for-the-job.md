## #7053 - "Between setups" is one choice of the whole job

The Post window and the setup's Post page write a changed "Between setups"
on every setup and on the document, in one undo step. So a setup that is made
later, or that follows the document again, posts with it too. Before, the choice stayed on the active
setup: the job posted from there and was refused from the other setup.

- Only this option goes to the other setups. The skip switch, the output, the
  threading and the end units stay with their own setup (#1526).
- An older job whose setups disagree is refused by name as before. The refusal
  now has the button "Write one file per setup".
- MCP's `set_post_options` writes the setup that it names, as its text says.

Dropped: a post that takes the active setup's word without a comparison. The
refusal keeps a program from being posted half one way.
