## #7707 - Pin hard-link refusal on multi-file post outputs

**Decided.** Keep `crates/app/src/posting_write.rs` unchanged and pin hard-link refusal across all three Unix post-writer paths (`write_all`, `posting::post_mounts`, and `posting::job::publish` with hard links created both before and after `Inputs::capture`).

**Why.** `refuse_shared` (`crates/app/src/posting_write.rs:323`) already keys existing files on Unix by `(meta.dev(), meta.ino())` (`FileKey::Id`), so hard links, symbolic links, and mixed hard-and-symbolic links are refused by name before any staging or replacement runs. `job_publish.rs` already pinned hard links created after `Inputs::capture`; the new tests pin `write_all`, `post_mounts` (`BetweenSetups::FilePerSetup`), and hard links created before `Inputs::capture` on both mount and per-operation jobs.

**Dropped.** Adding a Windows file-index lookup (`windows_by_handle` is unstable in `std`, and a `windows-sys` or `same-file` dependency is out of scope without maintainer approval). On non-Unix targets `file_key` keeps `std::fs::canonicalize` as decided in #7417.

**Cost to change.** Local to three test modules (`crates/app/src/posting_write_shared_tests.rs`, `crates/app/tests/between_setups/shared_file.rs`, `crates/app/tests/document_copy/job_publish.rs`).
