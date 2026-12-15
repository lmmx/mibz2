# python-zero-extra-copy: uninitialised `bytes`, filled from the tail

Investigation record of claim [`python-zero-extra-copy`](../../frontier/claims/python-zero-extra-copy.toml),
mechanism `python-uninit-pybytes-tail-fill`. Append-only: attempts and results are added below,
and the contract and decision rule are frozen as written here before any measured data.

## The mechanism

`mibz2.decompress()`, `BZ2Reader.read()` / `mibz2.open().read()` (through `Reader.readall()`)
and large `read_full()` results decode into one `Vec<u8>`. A Python `bytes` keeps its storage
inline, and the abi3 Limited API has no `_PyBytes_Resize`, so the result can be made only once its
length is known, and then the bytes are copied into it. Through PyO3's `PyBytes::new` the source
and a fully resident result coexist (about 2x the output at the peak). `new_with` is no better,
because it zero-fills the result first.

`src/tail.rs` and `bytes_from_vec` in `src/python.rs` make the result with
`PyBytes_FromStringAndSize(NULL, n)` (Limited API, no zero fill, so a large allocation's pages
stay untouched until written). They fill it from the tail in 8 MiB windows with the GIL
detached, and truncate and `shrink_to_fit` the source after each window. On Linux (glibc, musl)
that is an in-place `mremap` that returns the consumed pages. The expected peak is the output
plus one window plus the decoder's working set, and each byte is still copied once. Outputs of
8 MiB or less take the old `PyBytes::new` path.

## Frozen contract (written 15 December 2026, before data)

- **Pins.** Base A: master `9609e3ae515950a32c6111cd8409b203f42dcb3d`, its `maturin develop --release`
  extension `_mibz2.abi3.so` SHA-256 `f152ac50…b2652`. Candidate B: branch
  `build/python-zero-extra-copy` at `2040b331601794d44e705e496929e8451b51741d`, extension
  SHA-256 `8a65f5ed…8fee3a` (rebuilt from the committed pin, identical hash). Control A': a
  second copy of A's package, byte-identical (the A/A arm). Toolchain `1.99.1`, CPython 3.13,
  abi3-py310 build.
- **Machine.** This cloud container: 4 CPUs, 15 GiB, shared tenancy. It is not the i9. That is
  admissible for this change because it does not touch the decoder: the decode, its threads and
  its assembly are unchanged, and only the hand-over to Python differs. Rule 1 of
  PERFORMANCE-POLICY's memory-gain section names "a paired native end-to-end run reported in
  the PR (head against base, interleaved rounds, with an A/A control)" as sufficient evidence.
- **Corpora.** Primary: the bench's `wikidata.bz2`, built by `bench/wikidata.py` from the
  `bench-data` windows (SHA-256 `82f65ace…29915`, 11,854,933 bytes, 209,700,196 decoded).
  Secondary: `ab gen corpora 4`'s `text.bz2` (2,378,190 bytes).
- **Operations** (`ab.py`, `OPS`). Whole outputs: `decompress`, `open_read`, `reader_read`.
  Guards: `open_read_1m`, `raw_readinto_1m`, `open_lines`. Each is run at `t = 1` and `t = 4`.
- **Procedure.** Each measurement runs in a fresh interpreter. It records wall and process CPU
  for the operation alone, the process's VmHWM, and the output's SHA-256 (for `open_lines`, the
  SHA-256 of the concatenated lines). There are 7 interleaved rounds, with arm order shuffled
  each round under a fixed seed. One run decides (no re-run, except as the policy allows for a
  flagged primary regression).
- **Statistic.** Per cell, the median of per-round paired ratios (arm / A), with a 95%
  bootstrap interval of that median (4000 resamples, seed 1).

**Decision rule.** The A/A arm validates the run. If any A'/A cell's wall or VmHWM interval lies
wholly outside [0.98, 1.02], the run is INVALID and is disclosed, not used.

- **Exactness.** Every output's SHA-256 must be identical across arms and rounds, per corpus.
  Any difference is a STOP.
- **PASS** requires all of the following:
  1. Every whole-output cell on `wikidata` (`decompress`, `open_read`, `reader_read` at
     `t = 1, 4`) has a VmHWM interval wholly below 0.70 (a ≥30% cut, beyond noise).
  2. No whole-output cell on `wikidata` has wall or CPU with a median above 1.02 and an interval
     lying wholly above 1.00.
  3. No guard cell (any corpus) and no `text` cell has wall with a median above 1.02 and an
     interval lying wholly above 1.00. A `text` whole-output cell's VmHWM must not rise beyond
     noise (interval wholly above 1.00).
- **STOP** otherwise. A STOP is scoped to this mechanism at this pin.

Production acceptance is PERFORMANCE-POLICY §2's memory-gain rule, and it additionally needs
CI's paired bench and the B5 review (`tail::b5` under Miri and an independent adversarial
review). A PASS here is the paired native run that rule names, not by itself a merge.

## Results

(appended below, raw rows in `runs-2040b331.jsonl`)

### Run 1 (15 December 2026, 01:12–01:22Z): **PASS** on the frozen rule

Raw rows: `runs-2040b331.jsonl` (504 rows: 7 rounds × 2 corpora × 2 thread counts × 6 operations × 3 arms). The report is `python3 ab.py report runs-2040b331.jsonl A Aprime B`. The primary corpus appears as `wikidata-real.bz2` in the rows. It is the bench's `wikidata.bz2` (SHA-256 `82f65ace…`), built from the `bench-data` windows because the dump URL now returns 404.

**Disclosures.** A first start of this run was aborted after 6 rows. A `git stash -u` in the working tree unlinked its untracked output file while the run was writing to it. Those 6 rows were not read and are kept in `runs-2040b331-aborted.jsonl`. The run was then restarted from scratch with its output outside the tree. During the restarted run, the Python test suite ran once on the same 4 CPUs for about 7 s, which contended with a few measurements. The A/A arm is the guard against that.

- **A/A validity:** valid. No A'/A cell's wall or VmHWM interval lies wholly outside [0.98, 1.02]. The extremes are `text`/1 `decompress` wall 0.934 [0.914, 0.996] and `wikidata`/4 `raw_readinto_1m` VmHWM 1.0146 [1.0043, 1.0214].
- **Exactness:** PASS. Every output's SHA-256 was identical across arms and rounds, per corpus.
- **1. Memory:** PASS. The `wikidata` whole-output VmHWM, B/A, with its interval:

  | call | t | VmHWM ratio | MiB |
  |---|---|---|---|
  | `decompress` | 1 | 0.5606 [0.5606, 0.5607] | 437 → 245 |
  | `decompress` | 4 | 0.6404 [0.6354, 0.6542] | 474 → 305 |
  | `open_read` | 1 | 0.5626 [0.5625, 0.5627] | 439 → 247 |
  | `open_read` | 4 | 0.6078 [0.5878, 0.6218] | 480 → 291 |
  | `reader_read` | 1 | 0.5622 [0.5621, 0.5623] | 439 → 247 |
  | `reader_read` | 4 | 0.6170 [0.6005, 0.6220] | 477 → 292 |

- **2. Whole-output time:** PASS. No median is above 1.02 with an interval wholly above 1.00. Wall times were `decompress`/1 0.952 [0.888, 0.967], `decompress`/4 0.885 [0.875, 0.912] and `open_read`/4 0.935 [0.926, 1.002].
- **3. Guards and `text`:** PASS. The guard medians above 1.02 all have intervals reaching below 1.00: `wikidata` `open_lines`/4 wall 1.032 [0.975, 1.065], `open_read_1m`/4 1.028 [0.9995, 1.043] and `text` `open_read_1m`/4 1.020 [0.994, 1.061]. On `text`, whole-output VmHWM fell (0.866–0.881 at t = 1; 0.965–0.969 for the reads at t = 4) or was unchanged (`decompress`/4 1.003 [0.976, 1.077]).
- **Observed, outside the rule:** `wikidata` `open_lines`/1 VmHWM 1.065 [1.0645, 1.0672] (41 → 43 MiB). The line path is unchanged, so this is probably image or layout: about 2.7 MiB, well inside §2 rule 4's 64 MiB line.

**What this run means.** Claim `python-zero-extra-copy` is held by another peer, who implemented the same mechanism in #3394 (`python-uninit-bytes-handover`). That PR's own frozen run reached the same result. This run is therefore an independent replication, not a candidate for merge. The branch is preserved as evidence and as a source for #3394's Miri wiring (`src/tail.rs`, `miri.yml`). Its tests ran against #3394's head (84 passed; 34 under `PYTHONMALLOC=debug`), as did Miri on that head's `move_back_first`. Those checks are recorded in the B5 review on #3394 (review 6342646580).
