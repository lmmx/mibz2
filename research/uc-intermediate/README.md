# UC: a cheaper exact intermediate for inverse BWT

Campaign `uc-intermediate`, opened 2026-12-26 on the owner's direction. It runs on the session
branch `claude/focused-mayer-sr9l03`, which was cut fresh from origin/master `29ce1ebc829a` and is
unique to this session. The append-only round record is [LOG.md](LOG.md). The resumable state is
[MANIFEST.md](MANIFEST.md).

## Question

The campaign does not ask how to make the shipped constructor marginally cheaper. It asks **which
cheaper exact intermediate representation can replace substantial parts of Open's construction and
inversion outright**. A candidate's construction and consumption must cost less in combination than
Open's current route, above all on blocks with many short repeated contexts. Price the constructor
first, because almost every earlier representation died there.

## Objective

The objective is public Rust `decode_parallel` on 838,800,784 bytes of fresh contiguous Wikidata ×4
in **83.88 ms**, against **125.77 ms** in released 0.5.38. It is measured at ten unrestricted workers
on the i9-10900K. Excluded: recycled buffers, a precomputed index, CPU-specific dispatch, GPU and PGO.
Fresh contiguous output semantics hold throughout.

## Rules (frozen before wave 1)

1. **No PRs, CI requests, hardware runs or changes to master during discovery.** Leave the production
   and benchmark PRs of H81, b2v9 and LB64 (#4097, #4100, #4101, #4105, #4106) untouched. Use isolated
   local builds only where they are warranted.
2. **Evidence classes.** Never mix them:
   - **E0**: exact counts from the captures (the captures are oracles; see 4).
   - **E1**: deterministic simulation on this VM (Callgrind/Cachegrind, with named geometry).
   - **E2**: VM timings. These may only **reject** a body that is clearly unaffordable.
   - **E3**: prior i9 measurements, cited with their pins.

   Cloud wall times are never performance evidence. Every whole-call claim is a model forecast unless
   it comes from E3.
3. **Price the constructor first.** A family is entered only after its acquisition (every operation
   that builds the representation from the runs and the primary row) has been priced. The consumer
   is priced after that. Charge every indirect access, allocation, zero fill, guard, construction
   step, ordering transformation, refusal and fallback, live byte and downstream cost (spelling,
   RLE1, CRC, first touch, cache residency of the worker set beside the fresh output). No free
   ranks, anchors, parses, SA samples, LCPs or oracle metadata. A conditional allowance must be
   labelled as conditional.
4. **Oracles.** `T`, `sa`, `lcp`, and anything derived from them (ISA, LZ parses, positions) are
   analysis oracles. A mechanism that consumes one pays for its acquisition.
5. **Prior STOPs first.** Before opening a family, read its STOPs and their exact assumptions:
   `frontier/dead-ends.tsv`, `frontier.py evidence`, the inversion-discovery manifest (R1–R10,
   `claude/peaceful-hamilton-f8pwye`) and the paid-inversion-climb decision note
   (`claude/kind-davinci-g6kqat`). A rejected mechanism is reopened only on new evidence, or on a
   genuinely different operation that escapes its binding bound. The reopening cites the bound and
   the escape.
6. **Freeze before data.** Before any measured comparison, freeze its forecast, its exact contract,
   its decision rule and its budget in the wave file. Failed forecasts are kept.
7. **Splits.** Design uses x1 training blocks (ord < 117) and distinct dev blocks. x1 held-out blocks
   (ord >= 117) and distinct held blocks (ord % 50 == 25) are read only for frozen comparisons.
8. **Admission to a native build** needs an independently checked, charged whole-call saving at or
   above the frozen bar (model/CALIBRATION.md) and exactness on captures. Before integration it also
   needs malformed-input equality with the shipped decoder (error kind, block and bit). New or changed
   unsafe code needs an independent B5 review.
9. **Preservation.** After every wave, commit its exact inputs, code, model, counterevidence, decisions
   and next questions, push, and verify the remote SHA and that the commit can be retrieved. Do the
   same before compaction or any long operation. Large captures stay outside the repository and are
   regenerable: `captures/*.sha256` pins every file.

## Layout

| path | what |
|---|---|
| harness/ | capture harness (Rust, safe, against this checkout's crate) |
| captures/ | capture manifests and SHA-256 of every captured file |
| tools/blocks.py | numpy loader for the captures |
| map/ | route map of the shipped Open route (source-cited) |
| model/ | calibrated build-free cost model, prices, calibration controls, bar |
| census/ | invariant census scripts and raw outputs |
| waves/WN/ | one directory per wave: specs, pricing, checks, ranking, decisions |

## Replay of the shared inputs

```sh
W=$(mktemp -d)   # any scratch directory
git archive origin/bench-data windows/wikidata-20261019 prefix/wikidata-20261214 | tar -xC "$W"
cargo build --release --locked --example windows --example cut   # needs lbzip2 on PATH
python3 -B bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" target/release/examples/windows corpora/wikidata.bz2
python3 -B bench/wikidata_distinct.py build bench/wikidata-distinct.json "$W/prefix/wikidata-20261214" target/release/examples/cut corpora/wikidata-distinct.bz2
(cd research/uc-intermediate/harness && cargo build --release)
H=research/uc-intermediate/harness/target/release/uc-intermediate-harness
export UC_DATA="$W/data"
$H capture corpora/wikidata.bz2 "$UC_DATA/x1" 1 0             # 233 Open blocks, about 7 s on 4 cores
$H capture corpora/wikidata-distinct.bz2 "$UC_DATA/distinct" 25 0   # 119 full blocks
(cd "$UC_DATA/x1" && sha256sum -c "$OLDPWD/research/uc-intermediate/captures/x1.sha256")
python3 -B research/uc-intermediate/tools/blocks.py
```
