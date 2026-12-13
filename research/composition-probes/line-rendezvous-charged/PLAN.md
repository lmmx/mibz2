# Charge the O program to the arms that meet over it

Frozen before any timed sample. Investigation `decoder-composition--line-rendezvous-charged`, 13 December 2026. Follows [line-rendezvous](../line-rendezvous/README.md) (F/Q 0.86000 paired wall, 11/12, on a *supplied* O program). That record names what it left out: "inversion, discovery of launch dates and workers, sorting, resets … and delivery". This test puts the program's construction back on the clock.

## Contract

Same pins as line-rendezvous: I's constructor `research/synthesis/line_dates` at d5234fd9f, `research/inverse-floor` at 97e537db2, corpus `corpora/wikidata.bz2` SHA-256 82f65ace…9915 (431 blocks, 209,700,196 bytes). [charged.cpp](charged.cpp) keeps the executor, `make` and `valid` of `rendezvous.cpp` unchanged in substance.

Each arm's timed window runs from one start signal to the last meeting, on one persistent OpenMP team of four on CPUs 0–3 (active waiting), and includes:

1. **Build**, blocks distributed `dynamic,1` over the four lanes, each lane with its own reused scratch: `emit_runs` from the block's alphabet, symbol tape and origin; segments; weights; arrangement; `Engine::run(…, 0, 'O')`; placing the seed bytes in the block's 64-byte-aligned destination; folding worker j to j mod 4 into per-date streams.
2. **Plan**: `make(data, 1)` for S, `make(data, 8)` for Q and F, on one lane.
3. **Copies**: the line-rendezvous executor, meeting at every nonempty (block, date) for S and Q and at each group date for F.

Not timed: the Huffman parse that yields each symbol tape (the stock decoder pays this too); freeing the previous program; poisoning every destination byte with the complement of the reference; the full output comparison after every sample.

**Correctness (untimed, passed before freezing).** One untimed build reproduces 1,962,331 copies of 186,630,309 bytes; both plans have 2,373 events; `valid` accepts S, Q and F and rejects collapsed dates. Withholding every copy leaves exactly the 246 blocks that need copies wrong. Every timed sample must reproduce all 431 outputs byte for byte, or the run aborts.

## Decision rule

Warm triplet (SQF, excluded), then the six orders once and in reverse, as in line-rendezvous: twelve paired samples per arm.

- **Primary, charged F/Q wall.** Material saving if the paired median ratio is below 0.95 and F is faster in at least 10 of 12; material cost by the reciprocal rule; otherwise **not material once charged**.
- **Descriptive** (no verdict): F/S and Q/S charged; each arm's median build, plan and copy time; build's share of the charged wall; the paired F−Q difference in ms beside line-rendezvous's −2.942 ms.
- **Context** (no verdict, separate processes after the paired run): the stock decoder `examples/bzcat` at 4 threads on the same corpus, CPUs 0–3, output to /dev/null, 12 runs. Its time includes the Huffman parse that the charged arms exclude, so if the charged arms are slower the comparison bounds them; if faster it decides nothing.

Budget: one paired run (about 13 × 3 × 0.7 s) plus the context runs. No retry, no i9, no production claim.
