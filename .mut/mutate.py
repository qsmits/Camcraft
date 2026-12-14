#!/usr/bin/env python3
"""Mutation check of #4444 S7a: each mutation is applied alone, the named
tests run, and the result is KILLED (tests fail or do not compile) or
SURVIVED. Run from the repo root inside a lanes job."""
import subprocess, sys

M = "crates/motion/src/machining2d/kernel_budget.rs"
P = "crates/motion/src/machining2d/kernel_parts.rs"
Q = "crates/motion/src/parallel.rs"
R = "crates/app/src/commands/operation/regenerate.rs"
MOT = ["cargo", "test", "-p", "camcraft-motion", "--lib", "--", "kernel_parts", "parallel"]
APP = ["cargo", "test", "-p", "camcraft-app", "--test", "operations", "--", "each_job_of_a_regenerate_round_runs_as_a_batch_task"]

MUTS = [
    (1, M, "filter(|&n| n <= self.limit)", "filter(|&n| n < self.limit)", MOT),
    (2, M, "for k in (2..=want).rev()", "for k in (2..want).rev()", MOT),
    (3, M, "item.checked_mul(k - 1)", "item.checked_mul(k)", MOT),
    (4, M, "        (1, None)\n    }", "        (want, None)\n    }", MOT),
    (5, M, "self.budget.used.fetch_sub(self.bytes, Ordering::SeqCst);", "let _ = self.bytes;", MOT),
    (6, M, ".chain(p.part_walls())", "", MOT),
    (7, M, "vertices.max(1).saturating_mul(BYTES_PER_VERTEX)", "vertices.max(1)", MOT),
    (8, P, "sized(&SCRATCH, item_bytes(r))", "sized(&SCRATCH, 0)", MOT),
    (9, P, "let (fit, _hold) = self.budget.fit(want, self.item);", "let (fit, _hold) = (want, ());", MOT),
    (10, P, "let (fit, _hold) = self.budget.fit(want, self.item);", "let (fit, _) = self.budget.fit(want, self.item);", MOT),
    (11, P, "if wasm || batch { 1 } else { limit }", "if wasm { 1 } else { limit }", MOT),
    (12, P, "crate::parallel::in_batch());", "false);", MOT),
    (13, Q, "if cfg!(target_arch = \"wasm32\") || in_batch() {", "if cfg!(target_arch = \"wasm32\") {", MOT),
    (14, Q, "IN_BATCH.with(|b| b.set(was));", "let _ = was;", MOT),
    (15, Q, "IN_BATCH.with(|b| b.replace(true))", "IN_BATCH.with(|b| b.replace(false))", MOT),
    (16, Q, "            let _batch = BatchScope::install();\n", "", MOT),
    (17, Q, "            BATCH_TASKS.fetch_add(1, Ordering::SeqCst);\n", "", APP),
    (18, R, "FinishedRound(camcraft_motion::parallel::batch_map(self.0, |_, job| {", "FinishedRound(plain_map(self.0, |_, job| {", APP),
    (19, R, "FinishedRound(camcraft_motion::parallel::batch_map(self.0, |ix, job| {", "FinishedRound(plain_map(self.0, |ix, job| {", APP),
]

# The rayon map of the round before S7a: no batch mark, no count.
PLAIN = """
fn plain_map<T: Send, R: Send>(jobs: Vec<T>, f: impl Fn(usize, T) -> R + Sync + Send) -> Vec<R> {
    use rayon::prelude::*;
    jobs.into_par_iter().enumerate().map(|(ix, job)| f(ix, job)).collect()
}
"""

only = set(int(a) for a in sys.argv[1:])
for name, cmd in (("motion", MOT), ("app", APP)):
    r = subprocess.run(cmd, capture_output=True, text=True)
    print(f"BASELINE {name}: {'PASS' if r.returncode == 0 else 'FAIL'}", flush=True)
    for line in (r.stdout + r.stderr).strip().splitlines()[-3:]:
        print(f"    {line}", flush=True)
for n, f, a, b, cmd in MUTS:
    if only and n not in only:
        continue
    src = open(f).read()
    if src.count(a) != 1:
        print(f"MUT {n}: PATTERN COUNT {src.count(a)} in {f}", flush=True)
        continue
    new = src.replace(a, b)
    if n in (18, 19):
        new += PLAIN
    open(f, "w").write(new)
    r = subprocess.run(cmd, capture_output=True, text=True)
    open(f, "w").write(src)
    tail = (r.stdout + r.stderr).strip().splitlines()[-3:]
    verdict = "KILLED" if r.returncode != 0 else "SURVIVED"
    print(f"MUT {n}: {verdict} ({f}: {a[:60]!r})", flush=True)
    for line in tail:
        print(f"    {line}", flush=True)
