# R3 pass1-without-arena: Pass 1 reduced to what forward band simulation (P8) needs

Status: CHECKPOINT 1 (2026-12-24): source audit done; counting script next. Build-free.
Owner of this file: R3 inventor "pass1-without-arena". Raw outputs: rounds/R3/pass1-without-arena/.

## Question
Open's Pass 1 costs 2.046 ns per MTF record (33.41 ms x1 pf; map/prices.md s3 row `pass1`, status stale). If bands
come from forward simulation (principal P8), the arena and its gap interleaving disappear. What do P8 + Open's
wiring/chase/spell still need from Pass 1, what does Pass 1 do beyond that, what is the minimal per-record work, and
what saving is attributable to removing arena-specific work (vs generic tuning)? Can the F-piece table be emitted
by Pass 1 in one sweep, or does it need a second sweep over strips only?

## Findings so far (source audit, master 9792490c)
- Shipped Pass 1 = `construct_first_slot8` (src/open.rs:774-878; hot loop `process_chunk_slot8_avx2` :516-565,
  outlined `take_thick` :398-438). Stage timer = cost_probe Pass1 from `out.resize(n+16,0)` to just before
  `finish` (research/cost-map/patch_wt.py:180-197). Its outputs, and nothing else:
  1. per-byte thin queues Q_a in `out` (one 32-byte iota store + slot cursor store per thin run; push_slow per
     1008-rank chunk / epoch);
  2. strip list `edges` = (pos, tb, w<<8|c), 12 B per thick fragment, tb = thin rows of byte c before pos
     (retained-ranks to_field = thin_a; pre-R build stored thin_a + thick_rows[a] = rank_c(pos));
  3. counts thin[256] (lazy from slot cursors), thick[256], thick_rows[256], m, mark, mark_byte;
  4. continuation (127-cut) records merged inside take_thick; primary split at p.
- The arena's domain/image gap interleaving is NOT built in Pass 1: it is built by `rank_nodes_from_edges`
  (src/open/endpoint/out_scratch_flat/retained.rs:22-117) = elim_construct, two sweeps over the strip list
  (L-order: domain gaps + strip nodes + counting-sort scatter by byte; byte order: image gaps from tb differences).
- C (bucket starts) is known BEFORE Pass 1: `Runs.counts[256]` is produced by the MTF front (src/runs.rs:151-152).
- Prior generic Pass-1 levers (do not repeat): hot-loop-chain-pass1 V1-V16 all KILL (dead-ends.tsv:214-223, best
  kernel ratio 0.89 default / 0.97 JCC-32B, "at most ~1% of whole decode"); split-flatq (LIMIT split moved into
  MTF, FlatQ-u16) read back STOP #3800 (Wikidata x4 +1.2%, runs.bz2 -14.6%); mtf-fold STOP (dead-ends.tsv:59,
  text +35-47%).

## Plan (remaining)
3. Count records by class on 8 fresh blocks (fit 200,24,106,164; held 339,421,319,379); branch-model counts.
4. Derive P8 inputs from Pass-1 outputs only; verify exactly against oracle (lf/psi); count F-pieces, gaps,
   move-pointer merge, directory.
5. Price per class with cited primitives; attribute saving (arena-specific vs generic).
6. Verdict + next step.

## Mechanism (exact) / Exactness / Counts / Charged budget / Verdict / Replay
(pending)
