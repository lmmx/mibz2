# `bench-decode-into-r5-i9`: the fallback again, after its fix

Claim `whole-output-provisioning`, arm (c). Written 23 December 2026, before any i9 row of it. Owner decision, the same day:
take `decode_parallel_into` and `OutputBuffer` to production acceptance on all supported systems; confirm the fallback cells
that failed, with the relevant guards, by the rules as registered; and compare the API with what the library can already
do. **Nothing merges or ships on any outcome.** This is about calls after the first, and is no evidence about fresh-buffer throughput.

`r4` (`../r4/README.md`, read back in docs/journal/2026-12-23-decode-into-readback.md) found the memory of systems without `mremap` SLOWER:
3.180 times v0.5.35 on a first call at 4 threads. It grew by copying. It now fills and grows its vector by `decode_parallel`'s own code.

## What is run

The prototype at this commit against v0.5.35 (`de62367f`), on r4's cells, laps and files, for r4's numbers of rounds, default build.

| arm | build | what it calls |
|---|---|---|
| `0.5.35` | v0.5.35 | `decode_parallel`, each output freed after its call |
| `api` | prototype | the same; now at 4 threads too, not in the sequences at 10 |
| `into` | prototype | `decode_parallel_into`, one buffer for the process |
| `plain` | prototype, `--cfg mibz2_plain_room` | the same with other systems' memory, under Linux and glibc |
| `reader` | v0.5.35 | `BzReader::parallel_in_memory(data, threads)` and `read_to_end` into one `Vec`, cleared before each call |

r4's `bare` and `once`, which explained rather than judged, and its aligned build, which never decided, are left out.

## The rules

**r4's, by r4's code** (`score.py` calls `../r4/score.py`; on r4's own i9 rows it gives r4's classes and figures again). Rule 6 is the question:

- **6. Fallbacks: NO LOSS** if every deciding interval ends at 1.03 or below; SLOWER if a deciding cell or a guard is slower by over 1.03; else UNCLEAR.
- **1 to 5 and 7 are guards here**, unchanged: UNCHANGED, MATERIAL, NO COST, HOLDS, RESOLVED, WITHIN. Rule 3 is without its two cells on a buffer used once.

**One rule is added: `decode_parallel` on the general route, UNCHANGED**, by rule 1's limits. The fix split that route's assembly
into two functions, and r4 timed `api` on the direct route alone. x4 and the six files at 4 threads decide; text at 4 is a guard.

By r4's `chance.py`, with no difference anywhere rule 6 says NO LOSS 93% of the time and SLOWER 1%. One run. A void one is repeated only for a
named, fixed cause, and an UNCLEAR one is reported as it is. Void: r4's conditions, and any reader output that is not libbzip2's.

**What follows.** All good: the performance part of acceptance is met on 64-bit Linux, and for the other systems' code as far as Linux can
show. **macOS and Windows performance stays unverified until it is measured there.** Anything else goes to the owner as it stands.

## The comparison with the reader decides nothing

`into` over `reader`, paired by round: first call, first lap, later laps, each file once with every free, peak RSS and memory held. The
output is the same contiguous bytes, hashed. The `Vec` grows as `extend_from_slice` makes it, by doubling. A new reader is made for
each call, its threads started and joined inside the time, as `decode_parallel_into`'s are.

## Also in the bundle

`parity.txt`: the functions of the three builds compared instruction by instruction; a changed vector width fails the run.

`just bench-decode-into-r5-i9`, about 30 minutes with the builds; `just validate-bench-decode-into-r5-i9` is the dry run. `physical.py`
finds the least physical memory each arm needs (its results are in the journal); it is not part of the i9 run.
