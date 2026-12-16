claim: decoder-composition--strip-stream-split
by: codex
outcome: done
evidence: [executable checkpoint and reproduction](https://github.com/lmmx/mibz2/tree/d161dbf1e24a14a40f46b3f10a1ba6832af7ba37/research/composition-probes/strip-stream-split), [raw rows](https://github.com/lmmx/mibz2/tree/d161dbf1e24a14a40f46b3f10a1ba6832af7ba37/research/composition-probes/strip-stream-split/evidence)

The compact MTF front can drop every 127-row continuation and histogram
update. Emit one maximal event. In Open the difference between source
position and retained rank changes only at thick strips. Recover the
mark by inspecting the one batch straddling it. No per-thin position
increment or mark test remains. Exact admission is cheap on the outright
band because event count plus floor(n/127) bounds the old record count.

On Rust 1.99.1 the combined front and first pass took 0.9281 of the
shipping time in the median paired diagnostic over all 233 accepted
Wikidata blocks. The price includes 1,435,680 B of event capacity at
peak. Separating the two streams earlier lost the saving in the producer.
A carry across bitmap words removed both bitmap arrays but lost ground.

Fully paid x4, shuffled 12-round Xeon VM screen with four pool workers,
two copiers and a fresh contiguous Vec, gap/control API 1.0155
[0.8967,1.1500], through full sum 0.9988 [0.9050,1.1022].
The faster pool explains the large difference from public dispatch.
All 838,800,784 bytes checked before measurement. Error parity on 12,900
synthetic cases and 8,734 successful CRC rechecks. No transfer or
production change. Preserve the old compiler rank-store result separately.
Fresh output copying showed the largest variable summed span in the
instrumented control. Test it independently of the event stream.
