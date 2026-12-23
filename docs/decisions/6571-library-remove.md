## #6571 - Compare personal entries before removal (S17)

Keep the exact post text that supplied the displayed row and the complete
tool record selected for removal. Check them under the same file lock as
writers and offer Refresh on a mismatch. A name, timestamp or manifest
alone could miss an edit. A tool check leaves unrelated additions alone.
The shared write helper now refuses when locking fails, including on
network drives without advisory locks. These locks coordinate CamCraft
windows. An unrelated editor can still write outside the lock. Stronger
coordination would require support from that editor and the file system.
