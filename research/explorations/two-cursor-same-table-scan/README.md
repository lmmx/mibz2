# Two interleaved Huffman cursors inside a same-table selector run (explore, 4 December)

**Investigation:** `explore--two-cursor-same-table-scan` (mechanism `huffman-intrarun-two-cursor`).
**Status:** exploratory, measured on a 4-vCPU Xeon VM (2.3 GHz, AVX2/BMI2), exact on every
block. No frozen gate was registered, so nothing here qualifies a production change.
**Outcome:** the mathematical obstruction recorded by the 27 November self-synchronisation STOP
is resolved inside same-table runs, but the throughput lever is **STOP as prototyped**: the ILP
room it can reach is real on wikidata (ideal split 0.875–0.89× of the scan kernel on runs of at
least 200 symbols) and absent on text (0.97×), and the exact speculative mechanism keeps only
~1–4% of it (0.96–0.99× wikidata, 1.00× text) after its bookkeeping.

Master pin `1f1083a0`. Read-only mathematical material: `spin-arb/knuth-fascicles` at
`ad101d65` (`inventory/concepts/commafree-code.toml`, `transfer-matrix-method.toml`,
`basic-ram.toml`). Corpora: `wikidata.bz2` built from `origin/bench-data` by
`bench/wikidata.py build` (SHA-256 `82f65ace…`, checked; 431 blocks, 24,979,299 symbols); `ab gen`
`text.bz2` (`cd4c02f7…`, 30 blocks) and `records.bz2` (`78bc91db…`, 22 blocks) at this pin.

## The question and why it was open

The serial Huffman scanner is one dependency chain per block: load a root-LUT entry, shift the
bit buffer by the entry's length, form the next index (about 7 cycles a link, up to three
symbols a link). The self-synchronisation investigation
([huffman-self-sync.md](../../../docs/journal/2026-11-27-explore/huffman-self-sync.md),
dead-ends row 48) found bit-level sync cheap (median 3 codewords, mean 25 bits) but stopped on
the **symbol index**: a speculative decoder in the middle of a block does not know which of the
50-symbol groups it is in, hence which table to use, and index hypotheses never collapse. Its
scope left open "any scheme that learns the index exactly by other means (none known)".

Two observations make one such scheme:

1. `decode_runs` already coalesces consecutive groups that use the same table into one run.
   Inside a run the table cannot change, so a second cursor needs **no index while it decodes**,
   only to know where its output belongs, and where to stop.
2. A second cursor B in the **same thread**, interleaved step by step with the cursor A that
   owns the true state, learns its index **exactly** the moment A stands on a bit where B
   started a lookup: from there their futures are the same function of the same bits. Nothing
   is hypothesised, and nothing crosses a thread. The gain sought is instruction-level
   parallelism: two independent chains in one core instead of one.

A same-day sibling investigation ([knuth-phase-evidence-bound](../knuth-phase-evidence-bound/README.md))
shows the phase cannot be recovered from the bits by likelihood either: complete prefix codes give
every parse probability 2^-N, leaving 0.0314 bits a disagreeing symbol of evidence. The mechanism
here sidesteps that bound: it never infers the phase, it inherits it from the cursor that owns it.

This is not the stopped rolling two-lane interleave (two *blocks* in one thread, whose two
six-table LUT sets overran L1d): here both cursors share one table.

## Census: does the bitstream carry the room? (`two_cursor_sim.py`, exact, untimed)

The script parses every block, decodes the true path (failing unless each block ends at the next
magic), models the shipped lookups (up to three byte symbols within 10 bits; anything else one
slow lookup), and for each same-table run counts chain links for one cursor, and for two cursors
`max(A's links to the meeting, B's links from m to the run's end)` with B placed at
`m = run start + n/2 × Σ2^-l·l` (the table's Kraft expectation, available from the header).

| corpus | runs | median run | data bits in runs ≥ 512 / 1,024 / 2,048 bits | chain links, two cursors / one, all runs (header prior) | runs where the cursors meet |
|---|---:|---:|---|---:|---:|
| wikidata | 189,117 | 230 bits (2.64 groups mean) | 0.622 / 0.429 / 0.237 | **0.604×** (oracle midpoint 0.571×) | 92.1% |
| text | 121,718 | 197 bits (1.73 groups mean) | 0.361 / 0.177 / 0.077 | 0.619× (oracle 0.594×) | 91.6% |
| records | 293,831 | 398 bits (1.31 groups mean) | 0.413 / 0.144 / 0.004 | 0.709× (oracle 0.652×) | 77.6% |

So the chain itself could shrink to about 0.6× on wikidata. Symbols per lookup are 2.09
(wikidata) and 1.00 (records: no multi-symbol entries). The 8% of runs that "never meet" are
almost all lookup-phase lock-step, not missing bit sync: two greedy packings of the same codeword
sequence can stay out of phase indefinitely (all-3-codeword entries preserve phase mod 3). The
prototype removes that by letting A step one codeword at a time near `m`, so it stops on B's
first synchronised start whatever the phases (meeting rate 99.45% on wikidata with 48 recorded
starts; with the 16 of the timed build, 97.7% wikidata and 99.1% text on runs ≥ 200 symbols).

## Prototype and timing (`two_cursor_probe.patch`, test-only)

`git apply two_cursor_probe.patch` adds a `#[cfg(test)]` capture of each block's data-start
state, runs and tables in `src/block.rs`, `#[derive(Clone)]` on `Huff`, and
`src/huff/two_cursor_probe.rs`. Run:
`TWO_CURSOR_FILE=wikidata.bz2 TWO_CURSOR_ROUNDS=21 TWO_CURSOR_THRESH=200,400 cargo test --release --lib two_cursor -- --ignored --nocapture`.

Arms, all with the shipped root LUT and the shipped step (`peek_live`, entry load,
`skip_short_shl_low4`, one 4-byte store) and the scanner's existing u8 → u16 widening of each
run (so B's output, written to its own buffer, is widened straight to its final place: no copy
beyond what the shipped chunk flush already does):

- **one cursor:** each run as one chain, batches of four lookups a refill, then exact singles;
- **two cursors:** A from the run's start, B from `m` (Kraft prior until the block has decoded
  200 symbols of that table, then that table's realised bits a symbol); B records its first 16
  lookup starts and a checkpoint a batch; A tests for the meeting one codeword at a time only in
  the batches that can reach `m`; B is capped at `n/2 + n/8` symbols; an overshoot past the
  run's end is cut exactly from B's last checkpoint; the last run of a block (EOB) is always one
  cursor;
- **IDEAL split (diagnostic):** B starts on the exact true state of symbol `n/2` (an oracle), no
  records, no test, no cap: only whether two chains in one thread are faster than one.

Every arm reproduces the production symbols and the block's end bit on every block (431/431
wikidata, 30/30 text), checked before timing. 21 rounds, arm order rotated each round, on an
otherwise idle VM; three repetitions on wikidata ([raw](data/bench_final_rec16.txt)):

| corpus, runs ≥ | one cursor | two cursors (ratio of medians; paired median) | IDEAL split |
|---|---:|---:|---:|
| wikidata, 200 sym | 53.2–54.3 ms (2.13–2.17 ns/sym) | 0.963 / 0.964 / 0.989; paired 0.966–0.980 | 0.875–0.890 |
| wikidata, 400 sym | | 0.958 / 0.967 / 0.989; paired 0.973–0.976 | 0.912–0.945 |
| wikidata, 100 sym (earlier build, [raw](data/bench_v3_rec48_widen.txt)) | | 1.05 (bookkeeping per run dominates) | 0.816–0.826 |
| text, 200 sym | 22.1 ms | 1.004 / 1.007 | 0.968 / 0.972 |
| text, 400 sym | | 0.990 / 0.999 | 0.978 / 0.986 |

Accounting on wikidata (validation pass, runs ≥ 200): B decodes 9.1% of the runs' symbols in
vain (before the meeting and past the run's end), and A carries 54% of the kept work.

## What it shows

- **The index obstruction has an exact answer inside same-table runs.** A second cursor needs
  no index hypotheses: interleaved with the cursor that owns the state, it is placed exactly at
  the first shared lookup start, which is reached in 97.7–99.5% of runs (16–48 recorded starts) once
  the owner steps codeword by codeword near the meeting point. This corrects the scope line "none known" of the 27 November
  STOP for this case; it does not reopen that STOP (cross-thread, hypothesis-tracking).
- **The ILP room is there on wikidata and small elsewhere.** Two chains in one core cut the
  isolated scan kernel to 0.82× (runs ≥ 100) – 0.89× (≥ 200) with an oracle split on wikidata,
  well short of the 0.57–0.60× chain-link census: the kernel is partly throughput-bound (stores,
  refills, the widening), not a pure latency chain. Text has almost no room (0.97×): shorter
  runs, fewer symbols a lookup.
- **The speculative mechanism keeps little of it.** Per run it pays a cursor set-up, 16 records,
  checkpoints, a codeword-stepped meeting window, an exact cut, 9% wasted B symbols and several
  predictable-but-not-free loop exits. That leaves 0.96–0.99× on wikidata and parity on text: not
  a lever at the 2–3% level these VMs resolve, and below any adoption bar.
- **Station context.** Shipped wikidata is worker-bound at every shipped plan
  ([DECODER.md](../../../frontier/DECODER.md), fifty-ninth pass), so a scanner-only gain pays
  at 1–2 threads, and off wikidata the scanner binds but text shows no room here. A combined
  build would have to beat this prototype's overheads substantially before an i9 run is
  justified; none is queued.

## Knuth material: what was operative, what was missing

- **Operative — transfer-matrix method** (`transfer-matrix-method.toml`; propagation over a
  finite set of boundary states). The pair (true decoder's code-tree node, speculative node)
  over i.i.d. fair bits is a finite Markov chain; propagating it bit by bit from the stationary
  law of a non-boundary start gives, from the headers alone, **mean 26.0 bits, p50 13, p90 64,
  p99 185** to synchronise on wikidata (`sync_transfer_matrix.py`, all 431 blocks, tables weighted
  by their own runs' bits; [raw](data/sync_transfer_matrix_wikidata.txt)), against the corpus
  measurement of 25.4 / 13 / – / 171 (27 November, A). The dyadic-source idealisation is close
  enough to price the speculative cursor's waste per table before decoding, which a production
  version could use to choose runs.
- **Deficient — synchronisation of variable-length codes.** The inventory's only
  synchronisation concept is the commafree code (`commafree-code.toml`, 7.2.2): fixed block
  length, where every window of 2n−1 letters contains exactly one codeword and phase is
  recovered with bounded delay. bzip2 needs the variable-length theory: synchronising words of
  a prefix code's decoder automaton, expected and worst-case synchronisation delay
  (Schützenberger, Capocelli; Černý-type bounds), and above all codes **with an external phase
  counter** (here the 50-symbol group index), where bit synchronisation does not restore the
  state. None of this is in the fascicles; the commafree construction's guarantee (exactly one
  in-phase codeword per window) has no analogue for Huffman codes, which is why the 27 November
  hypothesis tracking could not be bounded and why this investigation had to learn the index
  from a cursor that owns it rather than from the code.
- **Deficient — cost model.** The basic RAM (`basic-ram.toml`, 7.1.3; Theorems R′, P′) bounds the
  *number of instructions*; the scanner's cost is the *depth* of a load-shift dependency chain
  and the overlap the core finds between chains. The census (0.57–0.60× chain links) and the
  measured IDEAL split (0.82–0.89×) differ exactly by what an instruction-count model cannot
  see: issue width, store and refill throughput. Knuth's mems/oops accounting has the same
  limitation; no fascicle concept prices latency or instruction-level parallelism.

## Next, if anyone resumes this

The one avenue left: a production-grade build that removes per-run overhead by keeping B alive
across consecutive same-table runs only when the transfer-matrix waste estimate and run length
(≥ ~400 symbols) predict a net gain, and that fuses B's output into the shipped chunk flush. Its
ceiling on this VM is the IDEAL split restricted to those runs (≈ 0.91–0.94× of the kernel on
wikidata, parity on text), so it should be measured as a scanner-at-1–2T or 9–10W lever only.
