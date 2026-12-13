# Strip absence with acquisition charged

*Investigation `decoder-composition--strip-absence-acquisition`. The [frozen plan](PLAN.md) was written at 09:06 UTC, before any timing (a 2-round unscored smoke run of the harness at 09:07:42, then the scored runs from 09:07:54 UTC), and is committed with the results. Local VM only; no workstation, adoption or production change.*

[#3149](../strip-absence/README.md) found that one persistent bit per F strip (Ever) removes 75.5% of failed address probes in Open's serial J replay and cuts that replay's wall time to .805 of Plain. Its clock started from prepared run columns. The [validation handoff](../../../docs/journal/2026-12-13-validation-swarm-handoff.md) left open whether the gain survives acquisition and a paid decoder. This record charges both.

## Result

Same 431 CRC-checked Wikidata blocks (209,700,196 bytes), same 4-CPU Xeon VM @ 2.10 GHz, all arms pinned to CPU 0, round 0 / triplet 0 excluded, 12 scored samples each ([raw P/E/B](cost.csv), [raw S/A](rounds.csv), [scorer](score.py), [readout](results.txt)).

| Arm | What the clock covers | Median wall |
|---|---|---:|
| P, Open Plain (#3149 `charge.cpp`, unchanged) | construction from prepared runs, raw inversion, byte placement, destruction | 2,472.7 ms |
| E, Open Ever | the same, with the strip bit | 2,058.3 ms |
| **S, stock `mibz2::decode`** | **the whole serial decode**: header, Huffman, MTF/RLE2, inverse BWT, RLE1, CRC, output | **506.2 ms** |
| A, stock acquisition | `block::read_item` + `runs::front`: Huffman, MTF/RLE2 into the column's run records | 84.5 ms |

Fresh E/P is .832 (recorded .805); P is within 1% of #3149's recorded median, so the host is comparable (rule 3).

**Rule 1 — no paid serial benefit against stock.** E / S = **4.07**: Ever's raw replay *without* acquisition, RLE1, CRC or delivery already takes four times the entire stock serial decode of the same blocks. Every E sample (min 1,850.7 ms) exceeds every S sample (max 540.6 ms). No acquisition method, however cheap, can make the Ever-equipped replay a faster serial decoder.

**Rule 2 — acquisition does not consume the relative gain.** With the stock run front as a lower bound on acquiring Open's input, g = (P − E) / (A + P) ≤ **.162**. Acquisition is cheap (A / S = .167); the bit's saving, 414 ms, is 82% of the whole stock decode. The gain is real but lives inside a path whose remaining cost is four stock decodes.

## What this answers

The strip-absence bit is a valid improvement *to Open's address directory*, not to decoding. The obstacle is not acquisition, which costs about a sixth of a stock decode, but Open's serial replay itself. Only a construction that runs Open's replay at well under a quarter of its present cost, or in parallel without a serial critical path, could make the bit matter for elapsed time; the bit would then be worth carrying, since its exclusion proof is serial-only ([#3149](../strip-absence/README.md#why-a-stale-mark-suffices): a stale clear bit across threads is unsafe). Spending a paid i9 run on Ever is not justified by this evidence.

## Notes on the comparison

- GCC 13.3 here, 14.2 in #3149; the same `-O3 -mbmi2 -mavx2 -mpopcnt` flags, its `reproduce.sh` passed every ledger, sanitizer and broken-control check on this host before timing.
- S decodes each block as its own single-block stream (the fixture's `.coded` files), so it pays per-stream setup 431 times; that only favours P/E.
- S output is byte-compared with every `.block` reference, and every block CRC checked by the decoder, before timing. A's run counts total 209,706,557 rows across the blocks.
- The harness ([src/main.rs](src/main.rs)) alternates S/A order by round; P/E/B follow #3149's balanced orders. Process-to-process, not interleaved: rule 1 needs no pairing, since the distributions do not overlap.

## Reproduce

```
bash research/composition-probes/strip-absence/reproduce.sh /abs/new/dir      # fixtures, checks
# build charge as reproduce.sh's `time` branch does, then:
OMP_NUM_THREADS=1 taskset -c 0 /abs/new/dir/charge /abs/new/dir/blocks > cost.csv
cargo build --release --manifest-path research/composition-probes/strip-absence-acquisition/Cargo.toml
taskset -c 0 research/composition-probes/strip-absence-acquisition/target/release/strip-absence-acquisition /abs/new/dir/blocks 13 > rounds.csv
python3 research/composition-probes/strip-absence-acquisition/score.py .
```

Code pins: #3149 probe at e6e8552c (master a9bc4113); Open source 4c76b4a2; corpus a0692452; stock decoder at master a9bc4113.
