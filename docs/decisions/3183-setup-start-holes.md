## #3183 - A setup keeps its start holes (flow slice 51b)

**Decided (several choices, each with its reason and what was dropped):**

1. **A component of its own on the setup entity, not a `SetupDef` field.** `SetupStartHoles` holds
   the list; absent is none. *Why:* `SetupDef` lives in `schema.rs` (over 400 lines) and has
   literal constructors in the loader, `CreateSetup` and `DeleteSetup`; a new field would grow files
   that must not grow and would make `only_setup_holds`' "shared" comparison see the holes as a
   setting. *Dropped:* the field. *Cost:* `DeleteSetup` snapshots and restores the holes itself
   (done here), and the document-copy census carries one more row.
2. **The file key is additive, with no version step.** `start_holes` rides the setup row through a
   `#[serde(flatten)]` struct (`project/setup_wire_dto.rs`), skipped when empty, so a document
   without holes saves byte for byte as before. An older reader drops the key; nothing that it posts
   reads the holes yet, so the drop changes no program. *Dropped:* a version step (unneeded while the
   generator does not read the holes). *Cost:* when a generator starts to read them, that slice must
   decide whether an old reader dropping them is still harmless. *Slice 51 final (51c):* the Setup
   home's Pick stores holes here, but a Wire Contour still takes its start from its own picks, so an
   older build that drops the key posts the same program. A version step is taken only when an older
   build that drops the key would post a different program: the slice that makes a generator thread
   from the setup's holes, not the operation's picks, asks the coordinator for the version number.
3. **The shape holds `made_by` from the start**: `{at: [x, y], made_by?: {op, at: [x, y]}}`. This
   slice stores, validates and reads it back; only slice 50 writes it. MCP `set_start_holes` accepts
   only `at` and refuses `made_by` by name, so no front end writes a tie before its slice exists.
4. **Limits**: each number finite and at most 100000 mm in size, at most 1000 holes, a tie's operation
   name not blank. A list breaking one is refused by the hole's 1-based number at the command and as
   a corrupt file at the open (before the first world write, #7822). *Dropped:* a check that the
   hole lies on the stock (the part frame and the stock can still move after the holes are stated).
5. **Two MCP tools**, `set_start_holes` and `get_start_holes`, rather than a new key in `get_job`,
   so `get_job`'s answer stays as it was.
