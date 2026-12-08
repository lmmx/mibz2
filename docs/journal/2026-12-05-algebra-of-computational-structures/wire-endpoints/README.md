# Reproduce the wire endpoint and chunk counts

**Cited pins.** M denotes entry master `4bc2911318a28685447596a3821b20ef052fb8af`. E denotes evidence `3db35a96a002bfcc72d4802789a185fe43048e0d`. B denotes corpus `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a:windows/wikidata-20261019/`. J denotes `docs/journal/2026-12-05-algebra-of-computational-structures`. The first rules are `J/wire-endpoints/registration.md` at `6a737c0eb4f0d7b0c92ec892d980c84aa74c1c78`. The follow-up rules are `J/wire-endpoints/boundary-registration.md` at `eac2de8ed47b4793beeb3e576508d9d1e0c1f7d1`. Paths relative to this directory below refer to the checkout containing this receipt.

**Checked input.** Follow the commands in [extract-basis.md](extract-basis.md) from the repository root, with W a new, absolute scratch directory. They verify all twelve compressed windows, recover 431 blocks and generate 233 traces. The native source bridge and its limitations are described there. The historical Rust comparison of the two wires is at M:J/row-wiring/cost. Each transcript supplies only the source, destination and real byte length to the endpoint verifier. Dense FL, the sort by destination, the reference traversal, shadow occurrence IDs and the output comparison are verification work. None is given to a proposed decoder.

**Checked commands.** Use Python 3.10 or newer, NumPy for the independent peak check, and a C++17 compiler. The following check the recorded files with `cmp`; they do not run a performance benchmark. The capacity-32 adapters pin their arena source by hash.

```sh
J=docs/journal/2026-12-05-algebra-of-computational-structures
D="$J/wire-endpoints"
python3 "$D/native_witness.py" > "$W/native.txt" && cmp "$W/native.txt" "$D/native_witness.txt"
python3 "$D/finite.py" > "$W/finite.txt" && cmp "$W/finite.txt" "$D/finite.txt"
python3 "$D/boundary_finite.py" > "$W/bfinite.txt" && cmp "$W/bfinite.txt" "$D/boundary_finite.txt"
c++ -std=c++17 -O2 -Wall -Wextra -Werror "$D/endpoints.cpp" -o "$W/endpoints"
"$W/endpoints" "$W/traces" > "$W/endpoints.tsv" && cmp "$W/endpoints.tsv" "$D/endpoints.tsv"
python3 "$D/peak.py" "$W/traces" > "$W/peak.txt" && cmp "$W/peak.txt" "$D/peak.txt"
python3 "$D/chunks.py" "$W/blocks" > "$W/chunks.tsv" && cmp "$W/chunks.tsv" "$D/chunks.tsv"
python3 "$D/boundary.py" "$W/blocks" > "$W/boundary.tsv" && cmp "$W/boundary.tsv" "$D/boundary.tsv"
python3 "$D/chunk_lines.py" "$W/blocks" > "$W/lines.tsv" && cmp "$W/lines.tsv" "$D/chunk-lines.tsv"
python3 "$D/band_weight.py" > "$W/bands.tsv" && cmp "$W/bands.tsv" "$D/band-weight.tsv"
python3 "$D/summarize.py" > "$W/summary.tsv" && cmp "$W/summary.tsv" "$D/summary.tsv"
```

**Checked interpretation.** Both orders cover precisely the same Open occurrences. Every unscaled ledger row describes one distinct block. Sum byte transactions and multiply by four for one primary x4 decode. A peak per worker is a maximum of per-block capacities. A supplied sparse record kept once per distinct block is a sum over the 233 blocks, without the factor of four. Neither quantity measures process RSS. Files `endpoints.tsv`, `boundary.tsv` and `chunks.tsv` cover different products. Their acquisition totals must not be added. `chunk-lines.tsv` and the four line-model columns of `endpoints.tsv` are conditional physical estimates. The small-cache column uses a cold direct-mapped 256 KiB cache, disjoint aligned arrays and final writeback. Its miss traffic is sensitive to virtual array spacing. Neither cache model measures the real decoder.

**Checked evidence basis.** The following paths under E contain the original timing observations. Each tarball has `raw_runs.jsonl` and `score.json`. Inspect its frozen build and consumer before comparing arms. For example:

```sh
git fetch origin evidence
E=3db35a96a002bfcc72d4802789a185fe43048e0d
git show "$E:oracle-crossing-faithful/run-20261207T063427Z.tar.gz" |
  tar xOzf - run-20261207T063427Z/score.json
```

| Cited tarball at E | Arm | Checked median ms | Checked IMC GB if quoted |
|---|---|---:|---:|
| oracle-crossing-faithful/run-20261207T063427Z.tar.gz | SCa0nL, real MTF, lent, all bytes | 78.394625 | 1.283689 |
| same | SCMa0L, supplied MTF, lent | 62.189931 | 0.997032 |
| same | SCa0L, real MTF, count on | 82.279905 | 1.262590 |
| oracle-crossing-nocopy/run-20261207T011001Z.tar.gz | SCMa0, supplied MTF, sink | 64.743686 | 1.096831 |
| oracle-crossing-mreal/run-20261207T013247Z.tar.gz | SC control | 107.493055 | |
| mtf-rle2-handoff-perpass/run-20261207T031906Z.tar.gz | SC control | 108.650217 | |

**Checked method.** The receipt audit compared the bundled SHA sidecars, process exits, decoded lengths and hashes, grouped the raw child walls by arm, and checked the reported controller readings. The faithful protocol is M:research/composition-probes/oracle-crossing-composition/faithful/README.md, with run source `4203df92737580b3c9044642b981cfa00f748c93`. Read M:frontier/DECODER.md and M:frontier/CAPABILITIES.md for the primary workload, and M:frontier/MODEL.md for scope and freshness of ideal-parts measurements. The historical 174.9 ms figure uses a pinned plan. The faithful oracle used unpinned ten-thread/eight-worker lending and read every decoded byte. The 1.10 GB measurement comes from a different arm and consumer.
