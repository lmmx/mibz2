# Investigation record: cross-block reuse of derived-column return words

Append-only. Registration frozen at `41906c58` (`registration.md`), base `origin/master` `42b7c1b8`.

## 7 December 2026, 23:40Z: corpus and first run (gate E failed; no metric read)

**Corpus.** `wikidata.bz2` rebuilt from `origin/bench-data` `a0692452` with
`bench/wikidata.py build` (431 blocks, 0 windows failed; libbzip2 and lbzip2 checks), SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Admitted 233, held out the
last 116.

**First run** (probe `de8c666d`): E0 `Σn = 104,398,845` exact. Continuity: `2,831,933`
occurrences and `422,571` distinct words against the registered `2,832,044` and `422,682`.
Gate E failed, so the probe printed no metric and none was read.

**Cause (definitional, found by reading the receipt's code, not the metrics).** The registered
expected values come from `dense-corpora-composition-tree-census` (`eval_single_fast`), whose
`k_anchor` and `sigma` use the *linear* text: when `orig_ptr`'s row lies outside `I(w)`, the
wrap-around word is split at the text boundary into two pieces (`k_anchor = k_i + 1`). Its cyclic
count `k_i` is `2,831,933`, which this probe's cyclic definition reproduces exactly. The
registration quoted the linear totals for a cyclic definition; I wrote it that way by mistake.

**Deviation (recorded before any metric).** To keep an exact independent gate, the probe now also
computes the linear words (the decoded text from `orig_ptr`, boundaries at every occurrence of
`w` and at both text ends) and gate E checks the registered numbers against them, together with
the cyclic `k_i = 2,831,933`. The frozen metrics and decision rule stay on the registered cyclic
definition; the linear metrics are reported alongside. The two differ by at most one word per
block.

## 7 December 2026, 23:50Z: census (probe `a4d71a02`, gate E PASS)

Run: `target/release/cross-block-return-word-reuse run wikidata.bz2 OUT` (4 threads, about 7 s
wall; not a measurement). Outputs `data/heldout_blocks.tsv`, `data/summary.txt`, manifest
`data/SHA256SUMS`. Fixtures: 2 unit tests (cyclic and linear words, BWT inversion) pass;
`cargo fmt --check` and `cargo clippy --release --all-targets -- -D warnings` clean.

**Gate E.** `Σn = 104,398,845`; cyclic occurrences `2,831,933` (= receipt `k_i`); linear
occurrences `2,832,044` and linear distinct words `422,682`, both equal to the routing receipt.
`U_1 = 17,720,977 B = 0.1697 n`, equal to the receipt's `U_1/n = 16.97%`, which this gate did not
require. `w` is `:` followed by two bytes on all 116 targets (the same 3-gram on every block).

| reference (re-segmented at the target's `w`) | `cov_bytes` | `cov_occ` | `cov_u1` | median block `cov_bytes` |
|---|---:|---:|---:|---:|
| **prev** (block `i − 1`, frozen) | **0.0254** | 0.1691 | 0.0095 | 0.0000 |
| prev4 (union of `i − 4 .. i − 1`) | 0.1575 | 0.8027 | 0.0679 | 0.1819 |
| control (`i + ⌊N/2⌋ mod N`) | 0.0286 | 0.4164 | 0.0072 | 0.0224 |

Linear words (reported only): `cov_bytes` prev 0.0254, control 0.0286.

**Decision (frozen rule).** `cov_bytes(prev) = 0.0254 < 0.25` and prev − control `= −0.0032 <
0.10`: **STOP**.

**Explanation (after the verdict; not verdicts).**
- In file order the held-out admitted blocks mostly alternate with non-admitted blocks (targets
  218, 221, 223, 225, …). The block immediately before a target shares no word with it on 69 of
  116 targets. So the frozen `prev` reference mostly measures an unlike neighbour.
- The kinder references do not rescue the line. Where `i − 1` is itself a held-out target (23
  targets), prev covers 0.0964 of the bytes. The union of four previous blocks, chosen after the
  data, covers 0.1575 of the bytes and 0.0679 of the single-use bytes. Both are below the 0.25 bar.
- The words that recur are short and frequent: 80% of occurrences are already in the four previous
  blocks, but the dictionary's bytes are 80.1% single-use words (`U_1`), and only 6.8% of those
  recur in the four previous blocks. The spelling and dictionary cost lives in the unique long
  words, and they are unique across blocks too.

**Scope.** Exact counts for one context family (the widest 3-gram, `:` plus two bytes) on the 116
held-out Wikidata blocks, references re-segmented at the target's own `w`, exact-match reuse of
whole words only. Not tested: partial-word (substring or suffix) sharing across blocks, other
contexts, other corpora, or a cache larger than four blocks. No timing, no store or lookup cost.
