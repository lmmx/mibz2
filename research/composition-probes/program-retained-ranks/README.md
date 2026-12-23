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
