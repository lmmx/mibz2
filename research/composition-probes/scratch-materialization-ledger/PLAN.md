# Scratch Materialization Ledger — Investigation Plan (Frozen Pre-Measurement)

## Scope & Orthogonality
Investigate orthogonal routes to reducing `mibz2`'s active ten-worker scratch footprint on the shipped direct route (`src/placed/contiguous.rs`, `src/open/out_tail_tour/program.rs`, `src/open/out_tail_tour.rs`, `src/open.rs`, `src/runs/ranks.rs`, `src/open/endpoint/`), strictly **excluding**:
- Rebuilding the 2 KiB shared-frame-pool prototype (`claude/loving-goodall-dg1hv3`)
- Reopening A2 (`#4114`, separate page tape / removing `rep stosb` fill)
- Filling dead scratch (`ClaimDead`, wave 4)
- `clflush` / streaming stores (wave 2, `#3936`)
- Huge pages (`owned-huge-first-touch`, wave 2)
- SMT lifecycle / `idle-smt-finish` work
- Already-STOPped encodings:
  - `wired-link-encoding` (3 B / 18-bit packed links)
  - `run-encoded OutQ32` (`dead-ends.tsv:32`)
  - `OutQ16` chunk shrinking below `1008/1024` (`dead-ends.tsv:73`)
  - `PackedWord16` (`dead-ends.tsv:108`, length in byte 15 of 16 B slot)
  - `arm_ls` / `SelfDesc16` with inline LONG copy (`dead-ends.tsv:195`)
  - `direct-literal branching & literal-stripped inline16` in the old 4-lane forward A7 walk (`dead-ends.tsv:35`) — note: must distinguish from `Program::spell` where a mask is already present or precomputed!
  - `call-scratch-acquisition` (`#3987`, parked demand-zero rank queue & short buffers)

## Question
Where does an active `Plan` (across the `Plan`/`Finish` boundary or inside a worker's `Plan` working set) unnecessarily materialize full-width or full-size intermediate data before its last use? Which exact smaller representations, bounded transient views, consumer-side rematerializations, or eliminations of genuinely redundant state reduce the **active working set** (distinct 64 B lines written/read & live across 10 workers / 40-slot queue, NOT merely allocation capacity) and clear a constructor-first net-cost ceiling calibrated against the `#4114` i9 physical traffic ledger?

## Calibration Anchors (Observed on i9-10900K, v0.5.38 / `a60552ac`, `#4114` & `TRAFFIC.md`)
- `decode_parallel`, Wikidata x4, fresh output, 10 unrestricted threads: **127.09 ms** (master `a60552ac`), **125.77 ms** (v0.5.38 release bundle); x1: **36.46 ms**; 3,532 distinct blocks: **631.2 ms**; text: **65.54 ms**.
- Physical DRAM traffic on x4 (0.839 GB output), medians of 24 rounds:
  - Read: **1.414 GB** (~23.7 M lines; ~25,400 lines/Open block? wait: 932 Open blocks -> ~25,400 lines/block total incl. output/syms/fallback; scratch refetch ~18,400–19,200 lines/block per `TRAFFIC.md`).
  - Write: **1.840 GB** (~30.9 M lines).
  - Total: **3.254 GB**.
- Measured i9 line & fill prices (`TRAFFIC.md`, #4104 A2 less base):
  - Extra DRAM read (dead line vs L3 hit, scattered chase order): **20–24 cycles/line** (interval 10–33 cycles/line; load stalls 22 [12, 32] cycles/line). Sequential lines cost less (unpriced directly; use 5–15 cycles/line sensitivity!).
  - No-read fill (`rep stosb` > 2,048 B): **12–15 cycles/line** (15 [11, 19] gross, 13 [6, 21] net per line filled). **DO NOT remove today's page-tape fill unless writes/reads drop at the memory controller!**
  - Clock anchor: ~4.8–5.0 GHz effective all-core (~0.20–0.21 ns/cycle; 10 workers -> 1 ms wall ≈ 48–50 M core-cycles total, or ~5 M cycles per worker-ms).
  - Note: A2 showed the 2 MiB/worker static-partition cache simulation missed the +160 MB read jump. Therefore every forecast MUST report:
    1. Exact bytes & distinct 64 B lines written and read (counted, not guessed).
    2. Separate sequential vs scattered line accounting.
    3. Both LRU and **random-victim** 20 MiB shared-L3 replay (since random victims matched i9 1.414 GB reads best in `TRAFFIC.md`).
    4. Uncertainty band spanning 10–33 cycles/line (DRAM read difference) and 0–100% fill-price sensitivity.
    5. Explicit overlap with `b2v9` (PR #4106, cheap strip constructor) and the shared frame pool (`claude/loving-goodall-dg1hv3`, stage pools v2 + 2 KiB arena frames).

## Candidate Families (Pre-Measurement)
1. **Page tape compaction (`Buffer.pre` in `Program`)**:
   - `T1`: `mask32 + low32 + high_k` (32-code quantum: 4 B `u32` mask + 32 low bytes + `k` high bytes for `code >= 256`). Exact for all `dict_len <= 65,536`.
   - `T2`: `mask32 + low32 + nib4_k` (4-bit high nibbles when `dict_len <= 4,352`; fallback to `T1` otherwise).
   - `T3`: `ULEB128` varint (`< 128` -> 1 B, `< 16,384` -> 2 B, else 3 B).
   - `T4`: Byte-escape stream (1 rare escape byte).
   - `T5`: Exact `max_pages` / `N`-segment slack trimming (measure `max_pages - num_pages` and segment tail waste; check `rep stosb` interaction).
   - `T6`: Sequential variable-length packed tape buffer (no fixed `N = 96` partial-page holes).
2. **Dictionary compaction & dead-entry elimination (`Program.slots`, `widths`, `long`)**:
   - `D1`: Strip literal entries `0..256` from `slots` & `widths` (index `w - 256`; keep exact literal handling in `spell`).
   - `D2`: Single `u64` inline-7 slot (`len <= 7` inline + len byte 7; `len >= 8` -> `(off: u32, len: u24, tag: 0xFF)` into `long`; eliminates `widths: Vec<u8>`!).
   - `D3`: Two-tier `[u8; 8]` inline + `widths: Vec<u8>` + `long` (for `len >= 9`).
   - `D4`: Flat packed byte pool + `u32` offsets (`4 B/word + total_word_bytes`; rematerialize slice on demand in `spell`).
   - `D5`: Inline-4 (`u32` slot) + `long`.
   - `D6`: Dead-word pruning (entries created by `seal_compact` or `interval_rle::edited_length` that are never referenced on the tape).
   - `D7`: Single merged backing allocation vs 3 separate `Vec`s (`slots`, `widths`, `long`) and exact `shrink`/capacity sizing.
3. **Plan-side intermediate representations**:
   - `S1`: `Strip8` (8 B/strip in `ranks.strips` and `edges[..3*ns]` during `rank_nodes_from_edges`, packing `from:20, to:18, w:18, c:8` with fallback for out-of-range).
   - `S2`: `ranks.lit` / `ranks.one` transient sizing / elimination.
   - `S3`: `RleMeta` (`aa_bands`, `suffix_bands`, `interior_bands`) representation audit.
   - `S4`: `edges` link width audit (note: 3 B / 18-bit links are already STOPped by `wired-link-encoding`; record exact baseline only).
   - `S5`: `outq` (`s.rle`) audit (note: `OutQ32` and shrinking below `1008/1024` are already STOPped; record exact baseline & `SPARE` waste only).
   - `S6`: `syms` (`CompactSymbols`) & fallback `Buffer.pre` / `Buffer.runs` audit across the 10-worker queue.
   - `S7`: Consumer-side rematerialization checks (e.g., rematerializing `Program.slots`/`long` or `interval_rle` edits or `page tape` at `Finish`).

## Constructor-First Price Ceiling & Stop Rules
For any candidate representation `X` to survive to prototype:
1. **Exactness & Safety**: 100% byte-for-byte identical output and malformed/CRC parity across all 233 Wikidata Open blocks, distinct blocks, and all 5 guard corpora (`text`, `random`, `records`, `runs`, `pattern`). Zero new `unsafe` preferred (if any, strict B5 preconditions).
2. **Active Working-Set Reduction**: Must measurably reduce **actually written/read 64 B cache lines** (not merely `Vec::capacity()`).
3. **Constructor-First Net Cost Ceiling**:
   - Let `saved_lines` = reduction in simulated DRAM reads + writes (and separate L3-resident active footprint delta) per Wikidata x4 call.
   - At conservative **15 cycles/line** (and sensitivity 10–33 cycles/line), compute the **maximum allowable added CPU cycles** (encode in `Plan` + decode/rematerialize in `Finish` + added branches/mispredicts/allocations).
   - **STOP** any candidate whose measured added CPU cost exceeds its ceiling (net wall <= 0 or interval not clearly favorable), whose net gain is below **0.5 ms** (<0.4% of 127 ms x4 wall) unless free/trivial (<20 LoC, zero regression on guards), or which repeats a historical STOP.
4. **No A2 Regression**: Any candidate affecting `Buffer.pre` sizing/allocation must preserve `rep stosb` fill semantics or explicitly account for the missing-fill read penalty (`+160 MB` observed in `#4114`).
5. **Adversarial & Multi-Epoch Checks**: Test `decode_limited` / multi-epoch growth, `text`/`random`/`records`/`runs`/`pattern`, and `peak RSS` before freezing any forecast.

## Corpora
- `wikidata.bz2`: 12 Windows from `origin/bench-data`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks (233 Open).
- `c00.bz2`: first 436 distinct blocks from `origin/bench-data` `prefix/wikidata-20261214/c00.bin` (cold, distinct).
- Guard corpora (deterministic `bzip2 -9`): `text.bz2` (3.6 MB Rust/docs), `random.bz2` (2.0 MB PRNG), `records.bz2` (2.34 MB structured), `runs.bz2` (3.6 MB run-heavy), `pattern.bz2` (3.6 MB periodic).
