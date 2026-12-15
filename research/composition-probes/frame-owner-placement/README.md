# One checked range per worker job

[Protocol](PROTOCOL.md). No production changes. The frame arm takes
the direct algorithm at #3486 and removes its global frontier of
pending blocks. One pass over the candidate headers recognizes the
geometry from [the address study](../../foundations/address/README.md).
Preview only short member prefixes and reuse those bytes. Every
principal job gets a disjoint range of exactly the level's row cap.
No predictor may cause an unchecked write. Each job must fill the
whole range, each block's own CRC must match, and all candidates
must form the exact physical chain up to end of input. Check after
joining. Refusal drops the speculative Vec before calling production.

## First screen

On the four-CPU VM 216 differential cases passed. There were 27
direct successes, 13 public recoveries and 176 matched errors.
All nine levels, singletons, prefixes, pairs and overfull groups
are included. Raw rows are in [data/v1](data/v1).

16 shuffled fresh-process Wikidata pairs gave API .7660
[.6820, .8605] vs current OpenCells and .9149 [.8127, 1.0300]
vs budget. The latter point is uncertain. CPU .8948 [.8084, .9903]
and peak RSS .9534 [.9501, .9568] vs budget. Against the original
#3430 API .9926 [.8808, 1.1185], peak RSS .9577 [.9542, .9613].
The VM was noisy and CPU counters are ticks. In particular the
budget and frame API medians were 201.23 and 203.83 ms. All three
other inputs declined grouping and ran production. That forfeits
the ordinary direct writer's benefit on those inputs.

The separate clocked build reads all bytes and times the same 420
principal blocks, 11 prefixes handled before dispatch. It also
charges a second CRC over raw scratch, giving away the discovery
and move and assuming hot bytes. Median over seven repetitions
after warmup, in summed worker span milliseconds for Wikidata ×1.

| workers | through raw and plan | of which plan | finish | hot CRC | optimistic share |
|---|---:|---:|---:|---:|---:|
| 1 | 428.82 | 14.09 | 157.85 | 12.67 | 27.1% |
| 4 | 547.47 | 15.74 | 176.16 | 15.15 | 24.4% |

The optimistic share is (plan + finish − hot CRC) / (through plan
+ finish). It includes first-touch costs an actual output cannot
escape. This is a gross opportunity, not a promised speedup.
The next step writes the raw block into the assigned slice and
repairs it there. Pay for the faults and any cost imposed upstream.

Use a full clone with both #3486 and its pinned controls fetched.
Use rustc 1.99.1, CPUs 0–3. Input directory as in #3486, and ref is
the decompressed Wikidata file (SHA-256
3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf).
Use a fresh directory d.

```sh
python3 -B stage.py "$d/v1"
python3 -B verify.py "$d/v1"
python3 -B run.py "$d/v1" "$inputs" 16 763521
python3 -B score.py "$d/v1" budget shipped vector
python3 -B hot.py "$d/price" "$d/v1" "$inputs/wikidata" "$ref"
```
