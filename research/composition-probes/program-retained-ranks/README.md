# Whole passes the fresh whole-output route still runs, and the facts that make them unnecessary

Investigation `decoder-composition--program-retained-ranks`, from master `0164e72d` (0.5.35).
Route: `decode_parallel` -> `placed::contiguous::budget` -> `OpenCells::try_program` -> `Program::emit`.

## Observation (exploratory, before the rule below)

4-vCPU Xeon @ 2.30 GHz VM, TSC laps round each stage, Wikidata x1, two workers, minimum of 9.
Million cycles, share of the instrumented worker total:

| Huffman | front | pass 1 | strip coordinates | node build | elimination | seal | wire | RLE1 edit | chase | emit |
|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| 91.8 | 70.5 | 71.2 | 4.5 | 28.5 | 59.1 | 28.4 | 32.2 | 8.7 | 56.5 | 191.7 |
| 14.2% | 10.9% | 11.0% | 0.7% | 4.4% | 9.2% | 4.4% | 5.0% | 1.3% | 8.8% | 29.7% |

## Two contracts

**A. `ret_start` in retained coordinates.** All 233 Open blocks are captured as Programs, and a
capture turns retained ranks off (`RankSkipProgram`), because the RLE1 edit needs `ret_start[b]`:
how many retained rows precede row `C[b]`. Only the absolute-coordinate constructor records it. The
number is `C[b]` less the thick rows before it, one scan of the strips Pass 1 already wrote. Given
that, the Program can take the retained constructor, and the absolute strip coordinates, the image
order array and the append-and-close node build are not run at all.

**B. Queue addresses from the front's byte counts.** Pass 1 grows 256 queues through a chunk
allocator because it does not know their sizes. The front has already counted each byte's rows
(`Runs::counts`). That bounds the byte's retained rows, so byte `a`'s queue can sit at its own
F-bucket address `C[a] + 16a`, contiguous. Chunk links, overflow chunks, the capacity check on each
run and wiring's refills all go. Unlike `split-flatq`, the front does not change and no block pays a
speculative entry. Cost: a sparse address range of about 2n bytes a worker, zeroed on demand.

## Frozen rule (written before either is built)

- **Exact:** output, or error kind, block and bit, equal to unmodified 0.5.35 on Wikidata, the
  generated corpora and mutated files, and the same `Program` accept or refuse decision on each block.
- **Primary:** `decode_parallel`, fresh output, whole call, Wikidata x1 and a held-out distinct
  Wikidata chunk no block of which is used for tuning, paired and rotated, in the default and the
  JCC-32B builds. **CONTINUE** to an i9 registration if the ratio's upper 95% bound is below 0.985 on
  both corpora in both builds; an arm that adds nothing to A by the same data is dropped.
- **STOP** an arm whose own stages (pass 1 to wire) do not fall. One distinct rescue each.
- VM results decide only whether an i9 run is worth asking for. No default changes here.

Predictions, whole call: A 0.965 to 0.98; B a further 0.97 to 0.99.

## Result (23 December 2026)

[Journal](../../../docs/journal/2026-12-23-front-writes-the-first-pass.md). By the rule above:

| arm | verdict | whole call, later calls, default / JCC-32B |
|---|---|---|
| A, `program-ranks` | exact; misses the 0.985 line alone, kept as the base of the next | 0.982 [0.976, 0.989] / 0.983 [0.978, 0.988] |
| B, queues at F-bucket addresses | **STOP**, by an oracle: exact sizes given free save about 2 of 71 Mcycles in pass 1 and cost 2 to 3 in wiring | not timed |
| D, `program-split`: B's rescue, thick runs told apart in the front | exact, passed on Wikidata; dropped, the next is faster everywhere | 0.968 [0.960, 0.977] / 0.969 [0.963, 0.974] |
| **E, `front-ranks`**: the front queues the ranks | exact; **CONTINUE to the i9** | 0.924 [0.915, 0.932] / 0.925 [0.917, 0.933] |

D and E were not in the frozen text: B's STOP led to D, and D's stage times to E. The exactness and
primary rules applied to them unchanged. The symbol floor and literal ceiling in `ranks.rs` were set
after `runs` came out 1 to 3% slower; the chunks `h02` and `h07` were first read after that.

- `results/pair-vm-0.txt`: A and D on Wikidata, 20 rounds, before E existed (their figures above).
- `results/pair-vm-1.txt`: all arms, Wikidata and held-out `h05`, before the two limits.
- `results/pair-vm-2.txt`, `guards-vm-4.txt`: with them, beside an A/A copy; `h02` is new.
- `results/pair-vm-3-final.txt`: the final source, 16 rounds, A/A copy; `h07` is new.
- `results/pair-vm-5-corrected-base.txt`: **the figures to quote**, 40 rounds: E is 0.901 [0.874, 0.928] / 0.929 [0.911, 0.947] on
  Wikidata and 0.925 [0.907, 0.944] / 0.909 [0.876, 0.944] on `h07`. In every earlier run the base carried an unused recorder in
  three functions (journal, section 5); here `oldbase` is that build and `base` has master's code. `pair-vm-4` is a noisy 16-round try.
- `results/guards-vm-1-contended.txt` ran beside a test suite: not evidence. `guards-vm-2.txt` and `-3.txt` are the `runs`
  slowdown before it was understood.
- `results/stages-final.txt`: cycles by stage. `stopped/`: B's and D's code.
- Held-out inputs: `hNN` is 12 MiB of chunk `cNN` of `bench-data:prefix/wikidata-20261214` (first 12 MiB of
  c05 and c07, last of c02), cut to whole blocks by `examples/windows`.

`pair.py` runs `examples/fresh_call.rs` builds; `examples/fresh_mutants.rs` compares damaged files between
builds. `i9/` is the registered recipe `bench-front-ranks-i9`.
