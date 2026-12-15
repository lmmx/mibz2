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

## Direct slice

In a second isolated image (`stage.py DIR slice`), reuse exactly the
same constructor and paged tour algorithms, with checked slices in
place of Vec resizing. Width and capacity do not depend on the file
name. OutQ, the dictionary, code pages and the emitted rows all use
the same frame. A final inline copy near the endpoint writes only
the remaining bytes. If the tour is short after evacuation, ordinary
inversion starts afresh from immutable run records. It never re-walks
the evacuated edges. The fallback also handles non-Open blocks.
No added unsafe code.

The unknown size after RLE1 does not require a guard band. The
first block starts out with the entire frame, including whatever
space the second block will ultimately occupy. A single successful
inversion already fits. Plan its run list and exact size. If that
size also fits, shift each displaced literal interval once in its
safe direction and fill runs on the backward pass. The second block
owns the remaining tail after that. [repair.rs](repair.rs) states
the order argument. The earlier
[in-place study](../rle1-inplace-shift/) priced reserving extra room
for maximum displacement or using a second buffer. This implementation
needs neither. It pays the final CRC over the settled output.

```sh
python3 -B stage.py "$d/count2" counts
"$d/count2/build/drive" slice "$inputs/wikidata" 4 write 2>"$d/count2.log" | cmp - "$ref"
python3 -B moves.py "$d/moves"
python3 -B stage.py "$d/v2" slice
python3 -B verify.py "$d/v2" frame slice
python3 -B run.py "$d/v2" "$inputs" 20 914213 shipped vector budget frame slice
python3 -B score.py "$d/v2" frame shipped vector budget
```

[Direct-use ledger and tests](data/v2). The separate counting
image took 233 direct slices with 209,697,662 raw and 209,691,304
settled bytes. The remaining small blocks are charged. The fresh
output matched the reference byte for byte. The differential test
checked 216 cases per arm. The mover alone passed 245,751 complete
binary strings through length 17, all 65,536 count pairs, 20,000
mixed growth and contraction programs and 45 boundary cases. Each
test gets exactly the larger of original and final sizes with red
zones on both sides. No test override in the timed executable.
