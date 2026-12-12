# Whole-Span Reverse Emission: Frozen Investigation Plan

- **Investigation:** `decoder-composition--whole-span-reverse-emission`
- **Mechanism:** `whole-span-reverse-donor-interval-emission`
- **Base commit:** `99bce787` (`master`)
- **Pinned sources:**
  - `bc5cde4d11bc5ca1c0c96f478c6a59c38be27714`: `research/composition-probes/exchange-seat-b/fibonacci-replay/check.cpp` and `docs/journal/2026-12-08-exchange/2026-12-12-0320-seat-b-fibonacci-replay.md`
  - `5f25620a9e72d8b19ec19b1b4b13856ed4cbb672`: `research/synthesis/differences/{recipe,emit,demand}.hpp`, `research/synthesis/diagonal/{test,projection}.hpp`, `docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar/bzip_column.hpp`
  - `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`: `windows/wikidata-20261019` (431 pinned Wikidata blocks, 209,700,196 decoded bytes; 233 large blocks > 500,000 bytes)

## Question

Starting from `bc5cde4d`'s exact zero-replay reverse byte forest, does lifting reverse emission from individual bytes to whole contiguous ready spans intersected against donor intervals (with and without exact self-overlap periodic closure) eliminate per-byte dependency lookups across:

1. All 11,807 marked primitive synthetic inputs (scalar exactness),
2. The Fibonacci shift obstruction family `k = 8..24`, and
3. All 431 pinned Wikidata blocks (exact decoded bytes and CRC-32),

while preserving the exact one-write-per-byte forest invariant (`written == E`, zero replay bytes)?

Further:
- Where does span fragmentation actually come from (initial literal widths, self-overlap stepping, donor-interval fanout splitting, or missing adjacency coalescing)?
- Which operations, passes or representations are **eliminated** vs **moved**, **deferred** or **shared** relative to `byte-rev`, `demand-whole`, `wave-bitmap`, and matched `mibz2` Open?
- Is there a discriminating structural finding or obstruction that directly informs the synthesis lane (and determines whether any follow-up representation or i9 question is justified)?

## Variants and Controls (frozen before running data)

All evaluators operate on the exact same placed `Program` (`n`, `literals`, `commands`) built by `5f25620a`'s pinned extremal-rank constructor:

1. `byte-rev` (Control 0, `bc5cde4d`): Bytewise reverse forest DFS on `Hits` binary interval tree (`O(R)` space, `N + E` queries, `E` writes, `E` parent `upper_bound` backtracks).
2. `demand-whole` (Control 1, `5f25620a::demand`): Top-down whole-copy demand DFS with `shift=6` destination directory (`N/64` ints); allows partial-request replay.
3. `demand-all-returns` (Control 2, `bc5cde4d::all_returns`): Top-down demand with all-depth cycle-seed shortcuts (checked on synthetic + Fibonacci; corpus checked on `demand-whole` as in `5f25620a`).
4. `wave-bitmap` (Control 3, `5f25620a::evaluate`): Multi-wave ready-bitmap polling (`N/8`-byte `Ready` bitmap).
5. `ws-base` (Candidate A): Whole-span reverse emission on the exact same `Hits` binary interval tree. Pop ready span `[a, b)`, query all donor intervals `S_i = [lo_i + dx_i, hi_i + dx_i)` overlapping `[a, b)`, compute `I = [max(a, s_lo_i), min(b, s_hi_i))`, `memcpy(out + I.lo - dx_i, out + I.lo, I.hi - I.lo)`, and push `[I.lo - dx_i, I.hi - dx_i)`.
6. `ws-period` (Candidate B): `ws-base` + exact self-overlap periodic closure. By Theorem 1 (disjointness of already-written `I` and unwritten `D = I - dx_i`), `q - p <= |dx_i|` whenever `I` overlaps `S_i` inside a self-overlapping command (`|dx_i| < hi_i - lo_i`). When `q - p == |dx_i|` and `D` remains inside `S_i`, `C_i` tiles the entire remaining contiguous region (`[lo_i, p)` for `dx_i > 0`; `[q, hi_i)` for `dx_i < 0`) with period `|dx_i|` in one fused fill (or `memset` when `|dx_i| == 1`), pushing ONE merged ready span tagged `skip_cmd = i` so `C_i` is not re-applied to its already-emitted self-children.
7. `ws-coalesce-diag` (Diagnostic C, structural upper-bound only — not queue tuning): BFS-by-wave reverse propagation with sorted merging of adjacent ready spans (`[a, b) + [b, c) -> [a, c)`) plus self-overlap closure, to measure how much span count is attributable to lack of adjacency coalescing (especially on Fibonacci vs Wikidata).
8. `ws-array` (Candidate D, only if donor-index cost is material after inspecting A/B): Lightweight flat donor-interval index (e.g. cache-friendly bucketed max-end array vs `Hits` binary tree) to separate tree traversal overhead from span-count economics.
9. `open-matched` (Contextual reference): `mibz2` production Open decoder timed on the exact same 431 pinned Wikidata blocks (pre-extracted block payloads vs full stream, single pinned thread on this VM), purely for paid economic scale — no production speed claim from VM data.

## Exactness Contract and Decision Rules

- **Hard exactness gate:** Every candidate must produce byte-identical output on all 11,807 synthetic inputs, Fibonacci `k = 8..24`, and all 431 Wikidata blocks (matching both dense scalar reference and stored block CRC-32), AND maintain `written == E` (zero replay bytes) and non-overlapping `memcpy` on every non-periodic copy.
- **Quantitative metrics (all blocks + 233 large blocks):**
  - Emitted spans (`hits`), donor-index queries (`spans_popped`), interval-tree nodes visited (`tree_nodes`), bytes written (`written` vs `E`), periodic-closure bytes & collapsed steps, peak frontier stack entries, width distribution histogram.
  - Paid wall-clock decomposition on the 233 large blocks (5 paired rounds, single pinned thread, `-O3`): constructor (`Program`), donor index build (`Hits`), emission/evaluation, and CRC-32.
- **Decision rules:**
  - **Elimination verified** if `ws-base` or `ws-period` reduces dependency lookups by >= 10x over `byte-rev` (404.25M) with exact `E` writes and clear structural accounting of what remains.
  - **Obstruction / boundary** if real Wikidata or Fibonacci exhibits unavoidable width-1 fragmentation; record the exact structural cause and whether coalescing (`ws-coalesce-diag`) rescues it.
  - **No speculative queue tuning, CRC fusion, or sparse-edit plumbing** unless a new representation makes it mathematically necessary.
  - **No i9 queue submission** unless a specific discriminating question emerges whose answer could change direction and cannot be settled on this VM.

## Finite Compute Budget

- Single 2-vCPU Linux VM session; <= 15 minutes total compile + benchmark wall time across all runs.
- Append-only raw CSVs and summaries under `research/composition-probes/whole-span-reverse-emission/`.
