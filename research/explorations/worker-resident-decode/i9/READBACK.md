# bench-worker-resident-decode-i9: the read-back

*Claim `worker-resident-decode`, continuation `worker-resident-decode--read-i9`. Research only;
it decides nothing in production. Owner direction for this read-back (18 December 2026, evening):
resident decode passes its frozen rule for the hash and the newline index but is not faster than
the shipped lent API. The follow-up is therefore a post-mortem and an attribution, not production
qualification. Its scope is full-decode throughput only, and work on a changed deliverable is out
of scope.*

## The run

- Pin `4e8c397727e2372accd09a12a391a700812e7cff` (branch `prototype/worker-resident-decode`,
  feature `worker-resident`), i9-10900K, recipe and rule as frozen in [README.md](README.md).
- Bundle `worker-resident-decode-i9/run-20261218T163334Z.tar.gz` on `origin/evidence` at
  `e5597b6b1bc4`. SHA-256 `333562ebdc8e2487c2d2624f7c5edd384ca6c33cfc20cd95d898dfcecc600daa`,
  checked against the bundle's own `.sha256` after download. `commit.txt` names the pin.
- Re-scoring: the pinned `score.py` is identical to master's. Run on the unpacked bundle, it
  reproduces `score.txt` byte for byte, apart from the idle-rate line, which is the same.
  Copies of `score.txt`, `outcome.txt`, `exactness.txt` and `commit.txt` are in
  [../results/i9/](../results/i9/).
- Not void. Every arm, consumer and arena count is exact at 10 workers (25 of 25), and the
  resident `decode_to_vec` output equals libbzip2's (`02949df2…3577bf`).

## Frozen verdict: KEEP (hash and newline index)

`res:2` / `base` wall at 10 workers, paired within a repetition, median of three:

| consumer | default | jcc32 | rule ≤ 0.915 in both | |
|---|--:|--:|---|---|
| hash (CRC-32C) | 0.5822 | 0.5759 | yes | **kept** |
| newline index | 0.6357 | 0.6436 | yes | **kept** |
| none | 0.7649 | 0.7753 | (yes) | failed at the VM stage, not keepable |
| JSON tokeniser | 0.9072 | 0.8948 | no | failed at the VM stage, not keepable |

The claim's kill rule asks for a 10-worker win over decode-then-consume beyond the 8.5% floor for
at least one consumer. Two consumers clear it with a wide margin, so the claim is **not killed**.
This verdict is frozen and stands as stated.

## What the rule could not decide: resident against lent

The rule compares resident decode only with `decode_parallel` followed by the consumer. The
shipped `StreamDecoder` lent path (`lent`) has no whole-output destination either, and the rule
reports it without letting it decide. The run started at 16:33Z, before claim `resident-vs-lent`
was registered (#3692, 17:55Z), so no addendum was frozen. That review's record,
[../../resident-vs-lent/README.md](../../resident-vs-lent/README.md), supplies the paired
comparison as reported numbers: `lent_pairs.py`, run on this unchanged bundle with the frozen
scorer's method. This read-back adopts its figures and does not recompute them.

| 10 workers | `lent`/`base` default / jcc32 | `res:2`/`base` | `res:2`/`lent` (paired) |
|---|--:|--:|--:|
| hash | 0.5719 / 0.5677 | 0.5822 / 0.5759 | 1.0172 / 1.0143 |
| newline index | 0.6278 / 0.6303 | 0.6357 / 0.6436 | 1.0149 / 1.0216 |
| none | 0.7589 / 0.7663 | 0.7649 / 0.7753 | 1.0154 / 1.0117 |
| tokeniser | 0.9402 / 0.9434 | 0.9072 / 0.8948 | 0.9440 / 0.9484 |

For both deciding consumers, in both builds and in all twelve repetitions, `lent` is faster than
`res:2` (by 1.4–2.2%). Resident decode is a large gain over decode-then-consume and **no gain
over what already ships**.

## Attribution (the owner's four parts)

Shares of the hash and newline-index gain at 10 workers, as far as the arms separate them:

1. **Lent's own share, the absent destination: all of it.** `base` pays about 219,000 minor faults
   and about 300 ms of system time a call; `lent` and every resident arm pay about 6,400–8,900
   faults and 20–30 ms. `base` moves 4.46–5.56 bytes through the memory controller per output
   byte; `lent` moves 1.11–1.31. Instructions per output byte fall from 14.8–15.1 to 13.4–13.7
   (the whole-output pass is gone). `lent`/`base` alone is 0.57 for the hash and 0.63 for the
   newline index.
2. **The reused per-worker arena: a 0.6–2% cost.** `res:0` (the shared pool's buffers, arena
   off) is within ±1% of `lent` and 0.6–2% faster than `res:2`. With the arena, memory-controller
   traffic is higher (`res:2` 2.42–2.61 B/B against `res:0` 1.76–1.84 and `lent` 1.25–1.31 for
   hash and nl), and so are LLC misses (37–40 against 27–28 per KB). Four arenas (`res:4`) do no
   better than two. The owner-first hand-off (`resof:2`) adds nothing.
3. **Consumption in the decoding worker's cache: zero for hash and nl.** `res:0` against `lent`
   differs only in where the consumer runs (in-worker, in file order, against the caller's thread
   after `read_block`): 0.9957–1.0091. The share of blocks drained by their own worker falls to
   0.18–0.30 at 10 workers, so most blocks are not consumed in their decoder's cache anyway. The
   one positive case is the consumer-bound tokeniser at 7–10 workers, where in-worker draining
   parallelises a serial consumer (resident 5–10% faster than `lent`). It reverses at 1 worker
   (by 43–48%), and the tokeniser failed the VM stage.
4. **Fill-free construction: unpriced, no fill seen.** No arm differs only by the fills
   (DESIGN.md: KILL #3678 stands, and the arena keeps its length). Instructions per output byte
   at 10 workers are equal within 0.02 between `res:2` and `lent` (hash 13.38 / 13.36, nl
   13.43 / 13.42, default), so no fill reappears on the resident path at a level the counters
   resolve.

## The frozen prediction, scored ([../DESIGN.md](../DESIGN.md))

| predicted | measured at 10 workers | |
|---|---|---|
| resident/`base` ≤ 0.85 per consumer | hash 0.58, nl 0.64, none 0.76–0.78, tok 0.89–0.91 | held for three consumers; the tokeniser missed |
| memory-controller bytes per output byte: resident ≤ 0.5 | `res:2` 2.05–3.08 | **missed** by 4–6× |
| `base` ≥ 1.5 | 4.46–5.56 | held |
| owner drains its own block for at least half the blocks | 0.18–0.30 (tokeniser 0.001–0.012) | **missed** |

## Scaling (the cliff the claim set out to explain)

Throughput in GB/s of output, default build (jcc32 within about 1%):

| arm | 1 | 4 | 7 | 10 |
|---|--:|--:|--:|--:|
| `base`, none | 0.66 | 3.09 | 3.93 | 4.29 |
| `lent`, none | 0.73 | 3.84 | 5.71 | 5.63 |
| `res:2`, none | 0.72 | 3.88 | 5.66 | 5.59 |
| `base`, hash | 0.64 | 2.51 | 3.11 | 3.20 |
| `lent`, hash | 0.72 | 3.81 | 5.70 | 5.60 |

Removing the destination removes the 4-to-7-worker cliff: scaling efficiency at 7 workers is
1.12–1.16 with the destination gone, against 0.69–0.86 for `base`. From 7 to 10 workers no arm
gains anything. That is true even though faults are about 7,000 a call and memory-controller
traffic is 1.1–1.3 bytes per output byte for `lent`, about 7 GB/s, far below what the i9's memory
can carry. CPU time per call is flat from 7 to 10 workers (`lent` none 1,022 → 1,039 ms). So the
plateau past 7 is neither first touch nor DRAM bandwidth. Naming its cause is the follow-up's
post-mortem (claim `worker-resident-decode-followup`); this read-back only reports the counts it
needs.

## Disposition

- Frozen verdict: **KEEP** for the hash and the newline index against decode-then-consume. The
  claim is not killed.
- Owner direction: **no production qualification.** The mechanism's measured gain is the absent
  destination, which `StreamDecoder`'s lent path already ships. The arena costs 0.6–2%, in-worker
  consumption adds nothing for hash and nl, and fill-free construction is unpriced with no fill
  seen. A scoped `frontier/dead-ends.tsv` row records resident decode against lent.
- The prototype branch stays pinned at `4e8c3977` (draft PR #3685, header `Claim: none`, not for
  merge) as the deliverable under R1.
- Next: the post-mortem and attribution under `worker-resident-decode-followup`, full-decode
  throughput only. In particular, what bounds throughput between 7 and 10 workers once the
  destination is gone.

## Reproduce

```sh
git fetch origin evidence
git show origin/evidence:worker-resident-decode-i9/run-20261218T163334Z.tar.gz > run.tgz
sha256sum run.tgz                      # 333562eb…0daa
mkdir bundle && tar -xzf run.tgz -C bundle
python3 -I research/explorations/worker-resident-decode/i9/score.py bundle/run-20261218T163334Z
python3 -I research/explorations/resident-vs-lent/lent_pairs.py bundle/run-20261218T163334Z
```
