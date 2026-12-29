# Sibling span tags: an online constructor for lockstep copies

**STOP at the frozen screen.** The tour can build exact copy records for its lockstep siblings itself, and those
copies reach further than #4010's twins: with twelve lanes they leave 70.1% of link reads and 67.6% of spellings,
against 76.0% and 74.4%. Under #4010's frozen copy pricing that is worth 35.5 ms on `10t_direct`, against 28.2 ms
for twins. But the bookkeeping costs 3.38 times the plain chase, and the per-visit interval update alone costs 2.0
times. The projected added cost is 71.0 ms against 24.9 ms allowed. The rule was frozen in [PLAN.md](PLAN.md) and
pushed (f8dbbe40) before any count or timing.

This is research under `decoder-composition--sibling-span-tags`. It makes no change to `src/`, the queue or a
release. The [log](LOG.md) is append-only.

## The construction

Two ranks are **lockstep** at a visit when every rank between them has the visited rank's word and consecutive
links. Two strands that stay lockstep for k visits spell the same k words, and the second one ends at the first
one's rank plus the offset. [Lockstep.lean](lean/Lockstep.lean) proves this for any link and word functions
(`lockstep_right`, `lockstep_left`). It has no `sorry`, depends only on `propext`, and was checked with Lean 4.37.1.

- **Wiring** gives each rank two 4-bit span fields: how many ranks directly below and above it are lockstep with
  it. Lane anchors break spans, so no copy crosses into another lane's segment.
- **Each lane** carries one recording: a start rank x0, its start in the lane's output, and an offset interval.
  At each visit the interval is intersected with the visited rank's span. An offset d that leaves at visit j,
  with j at least 2, gets a record: source, k = j visits, and exit x_j + d. Rank x0 + d gets a tag.
- **A lane that reaches a tag** copies k visits' words and resumes at the exit.

Unlike twin copies, no rank log, rank-to-visit scatter or neighbour probe is needed, and offsets up to 15 either
side count. Unlike Open^2 (iterated Open), no dictionary word is added: the copies come from output already
written.

## Census: exact and wider than twins

[census.rs](src/bin/census.rs), all 233 Open Wikidata blocks, pinned corpus. Retained ranks, links and word codes
are built exactly as in #4010's census. Every lane's code sequence equals the plain chase's, every rank is visited
once, and every copy's exit is asserted to be the recorder's rank plus d.

| twelve lanes | link reads / m | spelled / m | copies | bytes copied |
|---|---:|---:|---:|---:|
| twins (#4010) | 0.7599 | 0.7442 | 417,288 | 21.2% |
| **tags, the plan's policy** (a recording restarts when it dies) | **0.7009** | **0.6756** | 671,395 | 27.6% |
| tags, also restarting on a wider span | 0.6926 | 0.6479 | 1,187,616 | 26.8% |

In text order (one lane) the plan's policy leaves 0.6984 and 0.6727. Of 942,839 records written, 181,091 named a
sibling that had already been visited. [price.py](price.py) applies #4010's `copies()` to these counts.

| `10t_direct`, x1 ms | saved | copy work | net | bar |
|---|---:|---:|---:|---:|
| twins (#4010) | 28.17 | 9.18 | 18.99 | 10.58 |
| tags, the plan's policy | **35.50** | 10.97 | 24.53 | 10.58 |

## Screen: STOP

[screen.rs](src/bin/screen.rs) uses #4010's harness and its unchanged plain twelve-lane chase. The tags arm adds
span fields built inside the timed call, the interval update at every step, records and sibling tag stores when
siblings leave, and a test of the tag bit in every link word. It takes no copies. The runs covered all 233 blocks,
were paired and rotated, had one warm-up and 10 timed rounds, and used one worker on the 4-vCPU Xeon VM.

| | per pass | ratio |
|---|---:|---:|
| plain | 192.4 ms | 1 |
| tags | 649.4 ms | **3.377** [3.358, 3.390] |

The projected added cost is (3.377 - 1) x 42.64 ms x 0.7009 = **71.0 ms**. The frozen rule allows the saving less
the bar, 24.9 ms, which is #4010's reading. A stricter reading, net of copy work, allows 14.0 ms. Either way the
result is STOP.

**What consumed it** ([diag.rs](src/bin/diag.rs), after the verdict, 5 rounds):

| arm | /plain |
|---|---:|
| interval update alone: two field extracts, two minima, a select and one store, branch-free, no records, spans precomputed | **2.005** [1.955, 2.020] |
| screened kernel without wiring in the timer | 3.433 [3.341, 3.540] |

The plain chase does about 12 instructions a visit (callgrind) across twelve independent lanes. It is bound by
issue, not by latency, so any state carried per visit costs about as much as the step it rides on. The bare update
already projects 30.0 ms, above the 24.9 ms allowed, before wiring, records or tags.

## What this closes, and what it leaves

Taken with two earlier records, this closes the lockstep-sibling route on Open's tour:

- **Discovered at tour time:** twin copies cost 3.21 times the plain chase (#4010). Tags cost 3.38 times, and
  their bare interval update 2.0 times. A copy saves at most about 0.8 of a chase step for each chased visit.
- **Built before the tour:** Open^2 (iterated Open) removes 34% of visits but loses even with a free constructor,
  because the new words overflow L2.

A lockstep copy could still pay if finding it cost nothing at chased visits. That would mean knowing, before the
tour, which rank of each lockstep group is reached first and how long the group stays lockstep. Both depend on the
tour order, and computing them by pointer jumping costs about 5 ns a row (the word-capped doubling STOP).

## What this does not show

- Times come from a shared VM and one safe-Rust build of this crate, not the i9 or the production chase. The ratio
  is between two kernels in the same harness, as in #4010.
- Span fields are packed into high link bits that the harness leaves free. Production's link format was not
  checked.
- The census takes copies with an unbounded record table, and the screen caps a recording at 4,095 visits. Neither
  changes the verdict.

## Reproduce

From the repository root, with `corpora/wikidata.bz2` built from `bench/wikidata.json` (SHA-256 checked) and
`lbzip2` installed for that build:

```sh
cargo build --release --manifest-path research/composition-probes/sibling-span-tags/Cargo.toml
B=research/composition-probes/sibling-span-tags/target/release
$B/census corpora/wikidata.bz2                  # results/census-death.txt
POLICY=wider $B/census corpora/wikidata.bz2     # results/census-wider.txt
python3 research/composition-probes/sibling-span-tags/price.py
$B/screen corpora/wikidata.bz2                  # results/screen-vm.txt
$B/diag corpora/wikidata.bz2                    # results/diag-vm.txt
lean research/composition-probes/sibling-span-tags/lean/Lockstep.lean   # Lean 4.37.1, core only
```
