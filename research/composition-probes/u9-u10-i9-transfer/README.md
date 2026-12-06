# decoder-composition--u9-u10-i9-transfer

**Question (frozen 4 December 2026, before physical data; [PROTOCOL.md](PROTOCOL.md)):** on the
physical i9-10900K, does #2499's U10 complete decoder (and U9) beat shipped default decoding in
elapsed wall at equal total-thread budgets from 1 to 20 threads, with full-output parity, an A/A
control, text and runs guards and peak RSS, and at which budget does its VM 1T/par2 gain stop
transferring? Comparative development only: no default, port or adoption follows from it.

Owner direction of 4 December 2026 (decisions, #2500): physical experimentation on the existing
native cooperative runner does not wait for Podman housing.

**Registration (one ready pin, three single-corpus recipes):** candidate source `b540b5cb` (the arms and probe copy on master `e77fb2fd`, plus a format-only rustfmt of research/fused-scan-mtf, which `cargo fmt --check --all` reaches through the path dependency) on
`bench/u9-u10-transfer` (#2506, branch-only: examples/ab.rs arms, the investigation's repaired probe copy in
`probe/`, and the in-tree guard corpora); recipes `bench/cooperative/bench-u9u10-wiki.json`,
`-text.json`, `-runs.json` at the ready pin; scorer [score.py](score.py), frozen with the rule.

## Record (append-only)

- 2026-12-04: registered at ready pin `79c87a32` (#2506); queue rows on master. Not yet run.
- 2026-12-04: independent pre-data review of the ready pin: no blocker. Acted on before any data: the shipped reader at `parallel(T-3)` decodes on 1/3/5/7/9 workers at T = 4..12 against the probe's 3..11, so the worker-matched public-argument pair `zmcd-u10 / mibz2` is now co-primary and a T transfers only when both accountings agree; crossover wording made exact; the scorer prints the verdict and treats a wholly invalid guard panel as GUARD-UNKNOWN; probe per-thread CPU marked unreliable (last sample after join). Re-registered (digests changed) before data.
- 2026-12-04: **pre-physical validation on a 4-vCPU VM** (Rust 1.99.1, the pinned toolchain).
  - *Exactness.* `AB_SHA256=1`, untimed: every arm (`mibz2-b3`, `zmcd-u10-b1`, `zmcd-u9-b1`,
    `mibz2`, `zmcd-u10`) at 1, 4, 8, 10 and 20 threads gives the registered full SHA-256 on
    Wikidata (`3f075e30…`, 209,700,196 B), text (`d28ec633…`) and runs (`6969ab7d…`)
    ([data/vm_parity_sha256.txt](data/vm_parity_sha256.txt)). The timed harness also hashes
    every byte of every run.
  - *Liveness defect found and repaired.* #2499's pool loses a wakeup at termination when it
    has more workers than in-flight slots (8): U10 hung at 12, 14, 16, 17 and 19 workers
    ([data/vm_hang_before_repair.txt](data/vm_hang_before_repair.txt)); on the i9 it would hang
    a batch at T >= 10 and stall the runner. The probe copy in `probe/` adds one `notify_all`
    when the last job is taken; nothing else changes. After it, 1,080 decodes at 12, 16 and 20
    threads of all three probe arms on all three corpora finish
    ([data/vm_liveness_stress.txt](data/vm_liveness_stress.txt)).
  - *Error-path defect found, scoped, not repaired.* On a truncated or bit-flipped Wikidata,
    every arm reports the error (`Truncated`; `BlockCrc` with the same stored and computed
    CRCs), and sequential U9/U10 emit exactly the shipped decoder's prefix. The parallel U9/U10
    path, however, falls back by re-decoding sequentially *from the start* into a sink that has
    already received the parallel prefix, so it emits 102-172 MB where shipped emits 52-86 MB.
    The same fallback is taken for a false block magic in valid data (a worker error poisons
    the pool), so U9/U10's parallel output contract is not byte-exact outside inputs like the
    registered corpora. It cannot affect this experiment (full-output hashes are checked every
    run), but any port must emit only past the already-delivered prefix. Recorded so it is not
    mistaken for a measured property.
  - The A/A and budget arms, recipe validation (`cooperative.validate`, `validate_measure`)
    and the scorer on a synthetic complete grid pass. VM timings are interface checks only.
- 2026-12-06: **ready signals set and verified** at `79c87a3214edadced5a6e0ce80297e36c86ac48f` for `bench-u9u10-wiki`, `-text` and `-runs` (manual `run-signal.yml` dispatches 47669996230, 47669998445, 47670000414, under the 9 November standing authorisation; `git ls-remote` shows all three tags at the pin). The run requests of 5 December had been refused: their lease had expired, and every request on this head is refused because the `frontier.yml` `pull_request_target` run ends in `startup_failure` before any job (GitHub's new default restriction; registered as `prt-startup-failure`, #2551). Re-checked first: all three registrations validate at the pin, `git diff --quiet b540b5cb 79c87a32 -- src Cargo.toml Cargo.lock` holds, review 6201361654 is at the exact head with no blocker, no hold tag, no receipt or bundle for any of the three recipes, 4200 s registered against the 7200 s ceiling with nothing spent. Readback continuations `decoder-composition--u9-u10-i9-transfer--read-{wiki,text,runs}` wait on `evidence:<recipe>@79c87a32`. Physical transfer remains UNKNOWN until the bundles are read.
