# A Φ-copy chain step costs 0.64 of an `OpenCells` visit: the literal-chain route is closed

Investigation `decoder-composition--phi-chain-step-locality` (mechanism
`phi-chain-successor-walk-timing`, across `permutation-product-discovery`). It answers the timing
question that `decoder-composition--phi-literal-chain-units` left open. Registration:
[`registration.md`](registration.md), frozen at `b934cd1e` before any timing, then amendment 1
(`56ea6f69`), rescue P (`2285f999`) and rescue Q (`4f747764`), each committed before it ran.
Exploratory timing on a session VM (4-vCPU Xeon at 2.30 GHz, 48 KiB L1d, 2 MiB L2 per core),
one thread pinned with `taskset -c 1`, rustc 1.99.1. Crate `#![forbid(unsafe_code)]`, fmt and
clippy clean. Not the i9; nothing here prices a decoder or changes `src/`.

## The question

The chain-units census put the Φ-copy route at `D_C = 0.0952 n` dependent operations against
`OpenCells`' 0.130 `n`, but only by moving each chain-internal literal step (`0.0560 n`) onto a
compact successor array over `L`-run starts, plus a scan and links (`B_lin = 0.1998 n` in all).
With `κ` the cost of a compact step in units of the threshold's own unit, the route earns a paid
constructor comparison only if `κ < 0.62` (the chain walk alone charged) or `κ < 0.174` (all of
`B_lin` charged).

## Pins

- Base `origin/master` `b292ca46`. Corpus `wikidata.bz2` rebuilt with `bench/wikidata.py build`
  from `origin/bench-data` (431 blocks, 0 windows failed), SHA-256 `82f65ace…c29915`.
- Admission, `records_of` and `lf_and_interval` are the chain-units census's, byte for byte;
  `src/open_core.rs` is byte-identical to its copy (SHA-256 `92a27156…`). `src/open1.rs` and
  `src/open2.rs` are byte-identical to `packed-pair-walk-l3`'s (SHA-256 `b120aa05…`, `288910be…`).
- 233 admitted, held-out = the last 116, `n = 104,398,845`, `r = 7,508,693`. Binary hashes in
  `data/binary*.sha256`; data hashes in `data/SHA256SUMS`.

## Structure (exact; parity with the census)

The compact array has `r` entries (`sc[j] = next run number << 8 | letter`, 4 bytes each;
median 216 KB a block, 29 of 116 blocks above 256 KiB). Links (`LF z` a run start outside the
top-3-gram interval `I`) number **5,842,295 = 0.0560 n, exactly the census's `F − F_C`**, in
925,559 chains of at least one link (6.31 links per walked chain). `OpenCells`' retained visits
total **13,525,480**, the published pin. Gate 0 passed in every run: every `R_k` equals the
inverse BWT taken independently through `FL`; every chain equals a naive `LF` walk on the full
arrays; every link is visited once; `O_4` equals the inverse BWT on 116/116 blocks.

## Results

### Registered protocol and rescue P: VOID three times (kept)

| run | `R_4` spread (void > 1.25) | `κ_4` vs `n`-entry `LF` step (median; decides nothing) |
|---|---:|---:|
| attempt 1 | 2.488 | 0.334 |
| attempt 2 (the one retry) | 2.207 | 0.330 |
| rescue P (block-paired, 15 rounds) | 2.205 (round `κ_4`) | 0.461 (0.491 with `R` at its minimum) |

Only the arm that chases the 3.6 MB `n`-entry array slowed, by up to 2.5x in whole rounds; the
L2-resident compact arm stayed within 1.05-1.09. That is interference in this shared VM's memory
hierarchy. Pairing arms per block (rescue P) did not remove it, because the interference does
not land on one arm's sweep: it slows any DRAM- or L3-bound chase whenever it occurs. Raw rows:
`data/timing_*_void.*`.

### Rescue Q: VALID, **CLOSED**

Rescue Q prices a compact step against an `OpenCells` visit (the unit of the 0.130 `n` threshold)
using `OpenCells`' shipped four-lane walk (`O_4`), whose per-block retained map is L2-resident
too. 15 block-paired rounds:

| arm | ns per unit (median) | round `κ_O` median | min | max | spread |
|---|---:|---:|---:|---:|---:|
| `O_4` (`OpenCells`, per visit) | 3.636 | — | — | — | 1.031 (arm) |
| `C_1` (per link) | 4.378 | 1.204 | 1.181 | 1.227 | 1.039 |
| **`C_4` (per link, primary)** | **2.320** | **0.6372** | 0.6173 | 0.6532 | **1.058** |
| `C_8` (per link) | 2.206 | 0.6086 | 0.5902 | 0.6245 | 1.058 |

**Frozen verdict: CLOSED**, `κ_O = 0.637 ≥ 0.62`, as predicted (0.65). Under the frozen algebra the
Φ-copy route's time in `OpenCells`-visit units is at least `0.0952 + 0.0560 · 0.637 = 0.131 n`
with the chain walk alone charged and every other term of `D_C` at one `OpenCells` visit. Both
are optimistic for the route: those terms are `n`-entry `LF` steps (which cost 1.5-1.9x an
`OpenCells` visit in the quietest rounds here) and table accesses; and head detection (0.105 `n` of
compares), copied positions, ranking and the scan and links of `B_lin` stay uncharged. ROOM-ALL
would need `κ_O < 0.174`, 3.7x below what was measured.

Per-block `κ_O` (`data/timing_heldout_rescueQ.tsv`): median 0.599, range 0.488-0.806, 42 of 116
at or above 0.62, none below 0.174. The aggregate is above the per-block median because the
blocks with most links (the high-`r` blocks) have the slowest compact walks. Eight lanes
(`κ_O` 0.609) fall just inside the walk-only band. They decide nothing, and they would still have
to pay for everything listed above.

**Why the compact walk does not win more.** A compact step is about as fast as an `OpenCells`
visit (2.3 against 3.6 ns), not several times faster. Its array is as cache-resident as
`OpenCells`' retained map, and its chains are short: there is a new start every 6.3 links, which
costs a load and a branch. Four lanes buy 1.9x over one lane, and eight lanes add only 5%. The
locality it gains over the `n`-entry array is real (`κ` 0.33-0.49 against an `LF` step in the
least-interfered rounds), but `OpenCells` already has that locality.

## Transfer caveat

The i9 has 256 KiB of L2. 29 of 116 compact arrays exceed that size, and `OpenCells`' maps are
of a similar size, so both arms would move into L3 together there. Nothing here suggests that
the i9 would favour the compact walk more than this VM does. No i9 run is proposed.

## Files

- `registration.md`: the frozen question, arms and rule, amendment 1, and rescues P and Q, with
  the outcome of each run recorded before the next was registered.
- `src/main.rs` (`time WIKIDATA.bz2 OUT.tsv`; `PAIRED=1` gives rescue P, `RESCUE_Q=1` gives
  rescue Q), `src/open_core.rs`, `src/open1.rs`, `src/open2.rs`.
- `data/timing_summary_*.txt`, `data/timing_heldout_*.tsv`: per-run summaries and per-block rows
  (VOID runs suffixed `_void`). `data/binary*.sha256`, `data/SHA256SUMS`.
