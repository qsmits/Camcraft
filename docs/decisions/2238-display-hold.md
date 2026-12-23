## #2238 - Share the first traverse check in the window

The viewport asks whether a shown path is stale before the operation page draws its warning lines. The two display reads now share the existing first traverse warning cache. After an edit they evaluate the material and fixtures once per operation. The display hold reads suppression, review notes and the chip load from the current document.

The warning count and path signature alone do not describe the hold. A blocking gouge can replace a flute note on the same move. The existing display revision tracks toolpath replacement, and the cache also checks the mounted post inputs. The test compares the displayed hold with a fresh check across that replacement, suppression and clearing the warnings.

Posting and verification still request fresh warnings. The fixture seat check keeps its full input key because a setup can inherit stock cut by earlier operations.
