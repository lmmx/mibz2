# Selective labelled first-return reference

`first_return.py` supplies the missing selective first-return connection between
the existing sparse labelled-band operations and the top-three-gram constructor.
It advances unresolved intervals and freezes them at their first anchor return.
The result is an exact permutation of the anchor set in **original coordinates**,
with ordered word-DAG labels. It is a reusable Python reference and conformance
interface, not an online constructor record or a decoder speed improvement.

## Use and contract

```python
from first_return import Band, Domain, Words, first_return

words = Words()
a = words.intern(b"a")
b = words.intern(b"b")
domain = Domain(4, [(0, 4)])
anchors = Domain(4, [(0, 1), (2, 3)])
# Rotation: 0 -> 1 -> 2 -> 3 -> 0. Emit before taking each edge.
base = [Band(0, 3, 1, a), Band(3, 4, -3, b)]
result, counts = first_return(base, domain, anchors, words)
# At 0: next anchor 2, word aa. At 2: next anchor 0, word ab.
```

Run examples from this directory, or add it to the caller's Python import path.
The module imports the existing
[`sparse-labelled-coordinates/check.py`](../permutation-product-probes/sparse-labelled-coordinates/check.py)
Band, Domain, Words, validation and coordinate adapters; it does not copy them
into a second library. Inputs must use one valid shared word arena and valid
Domain objects. The constructor checks source/image covers, word IDs, common
ambient size and anchor containment before appending words to that arena.
Malformed domain intervals are rejected by Domain construction. Output words
remain arena-relative; an ID alone cannot identify another arena.

Each band `[lo,hi)` maps x to x+delta and emits a constant finite byte word.
For every anchor x, the result emits the concatenation from x through the
predecessor of its next **positive** visit to A. Empty words, fixed points,
sparse domains and multiple cycles are supported. Cycles missing A produce no
rows. The operation does not find an entry for an unanchored marked row or
silently replace the original permutation by its contracted orbit. Output bands
partition A but are not promised semantically minimal: distinct DAG shapes can
represent equal strings. `query` rejects coordinates outside A and charges word
expansion; generic callers choose their own output/stopping contract.

## Why it is exact and terminates

Initially each pending interval represents an identity path at its anchor
sources with an empty word. A pending record thereafter represents p^k on its
source interval, with the ordered k-edge word and no intermediate anchor hit.
Intersecting its image with a base band preserves one translation and appends
exactly the next source label. Splitting the new image at A's endpoints decides
membership uniformly. Returned pieces freeze; the remaining pieces retain the
induction invariant. Thus no piece can overrun its first return.

Every cycle that meets A has a unique preceding anchor for each of its rows.
The half-open paths from successive anchors partition that cycle. Therefore the
sum of all return lengths is exactly the number of rows in cycles meeting A,
at most |D|. The counter `weighted_steps` is that sum. Each nonempty interval
intersection accounts for at least one such row, so `intersections <= |D|` too.
Every anchor returns within |D| rounds; omitted cycles need never be traversed.
Filtering each original cycle to its anchors proves output bijectivity and its
cyclic order. These are mathematical arguments checked against finite explicit
oracles, not machine-checked proofs or Rust/compiler refinement claims.

Let B be input bands, a anchor components, m anchors and K intersections.
Validation sorts B images; index construction costs O(B+a). Advancing and
membership splitting costs O(K(log B + log a) + P), where P is the number of
partition pieces and P <= |D|. Sorting the final R records costs O(R log R),
R <= m. There is no dense row table in this operation, but the worst-case K is
still |D|. Expected hash-table interning costs are charged; no worst-case hash
bound is asserted. At most K new concatenation nodes are retained. No new
literal payloads are created. Input bands, anchor/component directories, all
input and intermediate DAG nodes, dictionaries and output records remain paid
storage. Temporary lists can retain old and new records simultaneously; the
reported record peak excludes input bands and constant local references.

The one-anchor 1,024-cycle witness needs 1,024 advances and retains 1,025 word
nodes for just one output band. Full anchors on the same uniform rotation need
two intersections in one round. Freezing prevents unnecessary continued powers;
it does not guarantee cheap long returns or a small retained DAG.

## Concrete top-three-gram consumer

[`top3gram.py`](top3gram.py) instantiates the contract used by
[`top_3gram_flat_c32_1lane`](../../frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md).
Stable sorting of L positions constructs FL, source labels are F bytes, and the
largest equal three-byte forward-word interval is selected, choosing the first
maximum on a tie. The anchor set is that interval union `orig_ptr`, including a
separate marked singleton where necessary. This is the same orientation and
selection rule as `reference_top_3gram_from_column` in the named Rust source.

The adapter deliberately materialises FL/F and performs dense discovery; all of
that work appears in its allocation measurements. It is a fixture/semantic
adapter, not the existing O(r) run-based discovery or its backwards trie.
Per-anchor destinations and full words are checked independently. `replay`
expands words around the marked cycle, then repeats that cycle to n bytes,
matching the named Rust consumer's multicycle convention. It charges expanded
output and does not implement the packed edges, flat dictionary or 32-byte-copy
layout. Periodic output is not evidence that one cycle visited every input row.
Empty words are valid for the generic operation but rejected by this byte-source
replay adapter. It assumes a valid constructor result and a byte-labelled input.

## Evidence and cost limits

The pre-data contract is commit `ceefbad8`, preserved in
[`INVESTIGATION.md`](INVESTIGATION.md). Baseline is
`916e47c5`; `data/finite.json` pins each implementation dependency by SHA-256.
Reproduce:

```sh
python3 research/labelled-interval-contracts/check.py
python3 research/labelled-interval-contracts/memory.py
```

`data/finite.json` records zero failures in:

- 125,162 exhaustive permutation/binary-label/nonempty-anchor cases through n=5;
- 1,000 seeded sparse cases through ambient n=64 with multibyte and empty words;
- 1,538 top-three-gram marked-row cases from all binary L columns through n=7,
  including 926 marks outside the top interval and 1,306 multicycle cases;
- 26 rejected invalid cases, and four explicit structural/cost witnesses.

The independent explicit row chase checks every destination, ordered word,
induced cycle and visit count. Existing rank compression/lifting also round-trip
every generic result. The consumer uses independent occurrence-count LF inversion
and a separate top-word census. A source AST check excludes range/row-adapter
calls inside the interval operation; it supplements, not replaces, inspection.
No Rust implementation was executed in this environment.

The complete checker took 9.99 user CPU seconds and 13,440 KiB max RSS, within
its 120-second/256-MiB bound (`data/budget-python.txt`). This is a resource-budget
observation, not a speed comparison. `data/memory.json` records Python 3.12
allocation observations on three explicitly synthetic 1,024-byte L columns:

| column | returned bands | retained DAG nodes | reachable representation bytes | construction peak bytes | replay peak bytes |
|---|---:|---:|---:|---:|---:|
| constant | 1 | 2 | 2,361 | 87,380 | 1,275 |
| binary periodic | 129 | 79 | 34,595 | 342,252 | 3,439 |
| JSON-shaped column | 11 | 865 | 120,705 | 312,356 | 2,518 |

Reachable sizes count the deduplicated Python object graph of bands, domain and
word arena, including its interning dictionary; they are not packed payloads or
marginal allocation deltas. `tracemalloc` peaks include dense adapter construction
or replay respectively, exclude pre-existing input/module state, and can vary
with Python allocator state. They are not process RSS or production estimates.
All literal payloads and retained intermediate DAG nodes are counted. The JSON
column is synthetic L data, not a sampled compressed corpus or decoded JSON.

The next consuming action belongs to the existing
[`permutation-constructor-golf`](../../frontier/claims/permutation-constructor-golf.toml)
investigation: use this contract as a differential oracle for a packed selective
constructor against the current backward-trie baseline, with a new frozen test
charging discovery, validation, DAG construction/reclamation, lookup and actual
consumption. This reference does not justify replacing the baseline or launching
a hardware run. Existing constructor STOPs and production gates are unchanged.
