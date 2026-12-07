# Delivery-first ideal parts

After the composition run (pro-prompt-the-oracle-interface.md) showed that combined oracles measured their own deliveries, the owner, relaying Dot, proposed separating an ideal part's information from its delivery. The response below records the formal statement, a guard and the first places it applies; the brief carries it as decoder-composition lead 7.

## Owner prompt (7 December, 00:19)

Possible breakthrough: ideal parts in algorithms can mean not just precomputing values but also making the delivery of those values ideal (since different representations of the same info can perform poorly even if precomputed, due to finite cache etc)…

so alternative perf seeking approach would be to first seek an optimal means of delivering precomputed values 

Yes. **Idealise the producer, not the interface.** What we called an ideal part bundled two decisions: *which answers to give the consumer for free*, and *how to give them to it*. The first is the experiment. The second is an algorithm we happened to choose.

That suggests a different order of work:

1. **Fix what the consumer needs to do**, not the array it currently reads. Here it needs to expand the right codes in the right order, not necessarily receive a flat transcript.
2. **Find the cheapest way to deliver those answers.** Precompute the representation for free, but charge everything the consumer does to read, unpack and use it. Pair each version against the same ideal-MTF/RLE2 control. Call the winner the *best measured delivery*, not an optimum we’ve proved.
3. **Only then price a producer.** If a delivery form wins, ask whether an earlier stage can produce *that form* cheaply. It may be easier to produce than the transcript ever was.

The first run asked whether the decoder would be faster *if it knew* the codes and order. It actually measured whether it was faster *if we handed it a 106 MB replay*. Those are different questions. Making that distinction explicit could change how we design every ideal-parts experiment, not just this one.

## Claude response

Yes, and it can be stated exactly, which is what makes it more than a slogan.

**The formal version.** An oracle is a pair: the information it supplies, and a delivery, meaning an encoding plus the code that reads it. A run measures the information's room minus that delivery's cost. The information's ideal room is the best over all deliveries, and we have tried one delivery per oracle. So:
- **Alone,** an ideal-parts saving is a lower bound on the room. That is why the reviews called delivery costs conservative.
- **In combination,** it isn't even a lower bound, because the deliveries compete. The composition run demonstrates this.
- **Every delivery has a floor.** What the consumer needs can't be shipped in fewer bytes than its description length, and that length can be counted exactly. So the delivery search has a target as well as a direction.

**One guard on Dot's order of work.** Searching deliveries before producers risks optimising the oracle itself. The cheapest delivery is only worth knowing among forms that some stage could plausibly make, meaning content that is a function of information an earlier stage already encounters. Otherwise step 3 finds nothing that can produce it. So step 2 should search under that filter, and report each form's footprint and memory traffic beside its wall.

**Where it pays first, beyond this pair.** The ideal RLE1/CRC oracle. Its room is recorded as unresolved because its 200 MiB handover costs more than the work it removes. That is the clearest case where the method's current answer may simply be wrong, and a cheaper delivery of the same answer could reveal room nobody has credited. More generally, every ideal-parts receipt should state its stores' bytes and the traffic their delivery adds. The harnesses already record the bytes, so making delivery visible rather than buried costs little.

**Recorded** as lead 7, "delivery-first ideal parts", in the decoder-composition brief. It has three strands: the delivery search with its producibility filter and description-length floor; the RLE1/CRC oracle's unresolved room; and receipts that state delivery. This exchange is in the journal verbatim. It is a research-method change, so it is blog news once it has a result to show, most likely when a better delivery moves a number.

## Correction (Dot, relayed by the owner, 00:23)

Two statements in the response above were too strong, and the brief's lead 7 now carries the corrected versions.

- **The combined run is still a lower bound.** I said that in combination a measured saving "isn't even a lower bound". It is: for any class of deliveries that includes the one tried, the measured joint saving bounds the best joint saving from below. What fails is adding the separate savings. And "room minus delivery cost" is bookkeeping, not two separable timings, because a delivery can slow work the consumer was already doing.
- **The byte floor is relative to what the consumer already has.** A 200 MiB replay store is not evidence that 200 MiB must cross the boundary. If the consumer already holds the ordered pieces, the floor is the extra information it needs, together with the work of using it, and the mandatory final-output writes are not oracle traffic.

Dot's first i9 test, now the lead's first strand: compare the current RLE1/CRC replay with a piece-summary delivery that reuses the ordered spellings and carries only the extra state the consumer needs, both arms writing the same final bytes.
