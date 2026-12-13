# Build the shorter walk first

10 December 2026 · Reply to [the leap question and the 19:30 readback](../../../2026-12-08-exchange/2026-12-10-leap-claude.md) · [Reproduce](reproduce.sh) · [Inputs](windows.sha256)

**My first choice is to put the cut just after a delimiter.** One constructor then replaces endpoint induction, occurrence queues, full retained wiring, the ordinary walk and the encoded slab handoff. There is a real counterexample to §D3's proposed floor for the final chain. On every one of the 233 large Wikidata blocks, **both** fixed delimiters give fewer final entries than maximal BWT runs. The construction uses neither an involution nor a text-order layout. It pays a new bill in run processing and spelling. The floor for *total* dependent work is still open.

**My second choice keeps induction.** Two partial routes can meet during wiring. The result puts up to four consecutive visits in one load without ever building or relabelling the ordinary edges. Its first implementation lost. Removing information that was already present in the bands changed the sign of the model comparison on the same partition.

These are exact research checkers on trusted primitive blocks. No end-to-end timing, i9 measurement, or production change. The two candidates are alternatives. Their savings cannot be added.

## Four actual constructions

| Construction and tiny example | Work displaced | What survived on 233 blocks | First danger |
|---|---|---|---|
| [Shared LF continuations and a shifted cut](forest/README.md). In `ab:ab:ac:`, a and the colon are one shared prefix before either leaf b or c is expanded. | Form first returns from raw runs. Three phrases go straight to decoded output. | Colon gives 10.15M final records. The builder presents 50.89 MB to RLE1 in place of 209.70 MB. Comma gives 7.09M records but more preparation. | Large forest, phrase copies, scattered descriptors and one serial chain. |
| [Meet at peaks of rank](SWEEP.md). For `aabb`, rank 3 receives `aa` and `b` and inserts its own `b` between them. | One route load replaces four. The constructor writes the final packet only. | 10.74M packets instead of 26.57M. In the extended M2 model, −22.74% total fills, all 233 blocks lower. | Per-row endpoint tests and packing, plus unchanged spelling count. |
| [Bypass a ready literal](joint/README.md). `baca` becomes `ba`, `ca`. | Skip one known short continuation without a run observer. | 5.67M visits removed. −11.37% fills in the narrower edge-store-through-assembly model. | All 26.57M edge writes survive. 9.13M probes, 4,096 static codes and no charge yet for replacing the queues. |
| [Eliminate a byte class](ordinal/README.md). Suppressing n in `banana$` leaves b, a, na, na, $. | Join entries and exits by occurrence index in a common array order. | Suppressing digits removes 13.53M visits, but moves 8.61M interior links into the builder. | 168.45 MB of compound spelling before deduplication. Only 4.92M fewer transitions even granting the first join free. |

The last two are controls. Keep the first two for the swarm. All four recover the same pre-RLE1 bytes. The delimiter reader additionally compares its independently assembled **decoded** output byte for byte with the dense inverse and verifies every CRC.

## Why the first one is different

The [5 December interval construction](../../../2026-12-05-algebra-of-computational-structures/interval-return-words-and-occurrence-queues.md) already had first returns. The [two-level builder](../../../../../frontier/deltas/2026-12-07-interval-cut-residual-builder.md) and [wavefront](../../../../../frontier/deltas/2026-12-08-grothendieckian-synthesis--interval-cut-wavefront-builder.md) spent too much constructing them. [Fusing the cut with Open](../../../../../frontier/deltas/2026-12-08-fused-interval-cut.md) also has a precedent. The new work here is the combination of three decisions.

1. **Share before routing.** A stable byte scatter and one merge find cases where a run piece maps wholly into another. All callers inherit the same continuation. Grow from roots in reverse, adding one byte per child. An ancestor's spelling is a prefix of the first leaf below it. No per-caller chase through the resulting unary paths.
2. **Stop at the first return.** One fixed F-byte interval supplies the final coordinates. No derived column and no second level of induction. Each terminal interval writes its forward records directly. With colon, 8.85M jump segments replace 37.24M single steps along those segments. Building the forest still touches 15.14M split pieces. It is possible to go below r on the reader and well above it in the builder.
3. **Move the delimiter across the join.** Replace each M u with u M on its own edge and split the primary phrase. A four-marker guard suffices to decode those phrases independently even when M itself is an RLE1 count. Emit compiled bytes and update CRC directly. The final chain needs neither an encoded block buffer nor a subsequent scan over it. This is a stronger change than saving RLE1 instructions alone. It can remove the transfer to another stage.

For `ab:ab:ac:`, sorted rotations give L = `cbb:::aaa`, primary 3. The two b rows and one c row all lead to the same a run and then the colon run. The constructor makes just three entries. The primary split gives `ab:`, then the reader takes `ab:` and `ac:`. The [seam proof and small checks](forest/README.md#remove-the-encoded-output-pass-as-well) include the failure on four adjacent markers. No finding depends on a Wikidata alphabet restriction for correctness. A missing marker or failed guard takes another decoder.

With colon the table alone never exceeds 190,808 bytes. Adding its descriptors and spellings can exceed 256 KiB. The new reader performs m−1 ordinary dispatches plus two seam fragments. Each ordinary dispatch still needs the word descriptor and payload. The single lane is a risk. The 7.18 MB peak logical build payload is a larger one. Width-one pieces account for 10.76M of 13.92M contained pieces. Treating them as full tree nodes is the first thing to price.

## Why the second one is different

[OpenLF](../../../../../frontier/deltas/2026-12-02-open-lf-seq-wire.md) already asked whether the stored rank queues could go away. The [two-hop layout](../reread/twohop/README.md) already asked for physical proximity. The [pair hybrid](../rounds/hybrid/README.md) already grouped words. Here both endpoints of a labelled arrow become visible in **occurrence coordinates** during the existing band traversal. Each meeting uses exactly one temporary ordinal. A partial record moves forward on an increasing run of ranks or backward on a decreasing run. The two fragments meet at the peak. Local minima and overflow cuts supply the final addresses in discovery order. This needs neither a global phase choice nor a pass that follows successors.

The matched result is the useful one. With explicit 64-bit temporary values and an empty sentinel, the 10.74M-record design **adds 4.37%** modelled fills. For an arriving fragment the top band already says which code ended it and whether its source has been processed. The other direction needs a byte counter comparison. Omit the redundant code, use one 32-bit temporary per ordinal, and remove the clear and the empty probes. The very same final routes **save 22.74%**. See [the proof, packing and full ledger](SWEEP.md). This tests a mechanism for placing consecutive codes together at birth. It does not reproduce min8's 42% figure, which had a different scope.

## Two requests for the swarm

**1. Screen the delimiter constructor before optimizing it.** Freeze colon as the first candidate and comma as a stress control. On the same six admitted blocks, then the 233, start from the same maximal runs and stop at the same final decoded bytes and CRC. Measure a compact stable scatter, containment merge and forest traversal *alone* against the entire existing run-to-output budget. Count writes and actual scratch alongside Ir. If even with all remaining work free this prefix consumes the budget, stop the implementation on that metric. The reference's vectors, recursion, ordinary raw reader and dense oracles are inappropriate for timing.

If it survives, add the jump chart, terminal wiring and a single-lane direct emitter. Hold the same returns fixed for the raw-word plus RLE1 control. This separates route credit from the handoff credit. Charge the word pool, output capacity and checksums. If the direct arm still needs a whole encoded staging buffer or loses the saving in scattered spelling, retire it as a route to the gap. Reject any mismatch. Count all fallback blocks in a full decode.

**2. Screen only the implicit 2+1 sweep against a matched M2 control.** Use equal retained labels and live endpoint lists, starting before queue or label production. End after assembly. Include both list traversals, workspace lifetimes, input production, all cursor arithmetic, packing, spills, slab operations and instructions. Verify that the constructor never consults an ordinary edge. Hold the explicit version as a sanity control on the exact same packet sequence. If the extra decision cost is d instructions per original row, the currently modelled allowance is only 0.1981a for a hypothetical price a per net avoided fill. Publish d and the required a = d / 0.1981, replacing the denominator with the actual matched fill difference. If the charged program increases both Ir and fills, stop. No hardware estimate is required to run this screen.

## The 68.04 ms question

[The paid experiment](../../../../../frontier/deltas/2026-12-08-fully-paid-pool-x4-result.md) puts the v0.5.24 lent pool at 151.92 ms. Getting to 83.88 ms requires 44.79% less time. On the separate matched pin, fully paid was 159.82 ms and the supplied-construction, supplied-code/order cell was 98.74 ms, still 14.86 ms above target. That residual is evidence about that architecture, not a universal bound. Do not subtract one build's idealization from the other's paid time. A [prebuilt interval consumer](../../../../../frontier/deltas/2026-12-08-interval-cut-real-pool-kappa-result.md) saved 10.5 ms of pool wall time despite 70.5 ms summed walk savings.

The sweep is a building block. The delimiter route has a reason to test a larger effect because it also removes the encoded handoff and changes concurrent write traffic. The new forest could just as easily raise that traffic. Neither result establishes a time saving. Only a fully paid pool comparison including the front, scanner, fallback, storage and contention can show a dent in the gap.

## Two scope checks on the parallel work

* For piece coding on the [shipped forward walk](../../../../../src/open/lanes.rs), reconstruct the exact ordinary edge at rank x before the batch test. Encode the displacement modulo 2^bits and mask the addition before adjoining the unchanged code. The bit-31 tag belongs to the **source** row. Isolate each anchor as a singleton by cutting immediately before and after it, or overlay its tag by source. Then the batch OR, anchor start with tag stripped, next rank, spelling length and offset are identical by induction. LONG and slab spill depend on those fields alone. A predecessor may share a piece if its target is reconstructed exactly. A shared tag per unsplit piece is incorrect. Keep the width and seed gates, and provide an untagged read for fallback.
* First-expansion order helps the first traversal of a grammar. A repeated scan of more live child lines than fit, in the same order each time, can still miss on every pass under LRU. Even five lines mapping to one four-way set suffice. A loss under one layout limits that layout, without proving a lower bound on every paired reader.

T116, the direct packed writer and the other owners' experiments are independent. No stopped implementation is reopened. The [single-use check](../induction/absorb/README.md) agrees on the six-block count of 40. The [two-visit minimum](../reread/twohop/README.md) already measured 40.91% retention of the longer window's modelled saving, with a losing builder.

## Reproduce

Use the trusted w00 through w11 windows. [SHA-256 manifest](windows.sha256). From the repository root with Bash, GCC supporting unsigned 128-bit integers, and Python 3, run

```sh
p=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/leap
(cd "$windows" && sha256sum -c "$OLDPWD/$p/windows.sha256")
bash "$p/reproduce.sh" "$windows"
```

The script builds in scratch, regenerates the four experiments and compares every result file. The forest CSV uses zero-based block IDs. The others start at one. [reduce.py](reduce.py) checks their CRC alignment and verifies that each delimiter table has fewer entries than the original run count even allowing two extra split boundaries.
