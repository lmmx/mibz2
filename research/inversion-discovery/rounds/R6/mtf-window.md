# R6 mtf-window: MTF ranks as free local side information (what Pass 1 can decide in a small MTF-record window)

Status: CHECKPOINT 1 (2026-12-24): inputs established from src/, model stated; counts running. Inventor: R6
mtf-window. Build-free.

## Question

RANKING-2 seed W3-5. At Pass-1 time the decoder holds, per MTF run record, the MTF index (rank),
the byte, the width (cut at 127), the running MTF list, and possibly global byte counts. MTF ranks are
a deterministic function of the L prefix, so the question is LOCALITY: which downstream decisions that
Open now makes in arena / elimination / seal / wiring are functions of an O(1) window of records plus
O(1) per-byte state, so that Pass 1 can emit them for ~O(1) uops per record? Decisions to measure:
strip F-bucket position, thin-queue order, band starts, identifier/literal-streak membership, C-thin
selection. STOP if no decision has a bounded window or the removable work is below the 8.05 ms bar.

## What the decoder has at Pass-1 time (master 9792490c, read-only)

- **Records.** `Runs.runs: Vec<u16>`, each `byte << 8 | length`, cut at CAP = 127 (src/runs.rs:30, :145-147).
  Written by the front: scalar `close()` (src/runs.rs:384-403) and AVX2 `emit!`/`long!` (src/runs.rs:752-800).
- **Global byte counts are known BEFORE Pass 1.** `Runs.counts: [u32; 256]` is accumulated by the front
  (src/runs.rs:436, :456 scalar; `cnt` :745, `f.counts = cnt` :907 AVX2), so bucket starts C[c] exist before the
  first record is read (`starts(counts)`, src/open.rs:567-574).
- **The MTF index is NOT in the record.** It exists only transiently inside the front: `nn = (s-1).min(255)`
  (src/runs.rs:446) moves `list[nn]` to the front (:447-449); the AVX2 front applies it as STEPS shuffles or
  `second()` (src/runs.rs:827-845). RUNA/RUNB zero-runs extend the open run (:420-427, :432-437). The 256-byte MTF
  list is front-local state. Pass 1 reads `rec & 0xFF` and `rec >> 8` only (src/open.rs:466-468, :533-535).
  Carrying the rank would widen the record (u16 -> 3 B) or fuse front and Pass 1.
- **n, p, CRC** come from the block header and the front (`r.len`, orig_ptr); `records_injective`
  (src/open.rs:446) and `seq_is_injective` (src/runs.rs:947) certify adjacent-record byte changes.
- **Pass 1's state** (src/open.rs:346-355, :370-388, :398-438, :457-560): running retained count m (D-rank),
  L position pos, per-byte slot cursors (thin queues Q_a, `write_iota16` 32 B store per thin run), per-byte
  `thick[a]`, `thick_rows[a]`, lazy `thin_of(a)`, strip records (pos, to_field, w<<8|c) with to_field = thin_a
  (retained-ranks; :378) or thin_a + thick_rows[a] (:380), the primary split (:420-436), mark/mark_byte.

## Plan

1. Model: a decision is Pass-1-local with window W if it is a fixed function of the records k-W..k+W (byte,
   width, MTF rank) and O(1)-word per-byte state, evaluated in O(1) uops. MTF rank is itself a function of the
   per-byte last-occurrence vector, so it adds computation, not information.
2. For each decision, derive what it depends on; measure the record distance to its deciding content on 8
   fresh blocks (fit 12 30 89 130, held-out 225 287 344 393); window conflict (Bayes) bounds; C-thin with R4 oracle.
3. Price the increment and the removable work; exactness; verdict.

## Mechanism or bound (exact)

(pending)

## Exactness

(pending)

## Counts

(pending; raw outputs in rounds/R6/mtf-window/)

## Charged budget

(pending)

## Verdict

(pending)

## Replay

(pending)
