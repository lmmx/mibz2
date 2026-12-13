# Can a finite issue window defeat equal aggregate prices?

decoder-composition--release-envelope, base 8f7edc766. Secondary analysis,
one local hour, no new queue use. Prior aggregate verdicts known. Use all
12 real and 12 supplied scan timelines at fa25974a0, x4 Wikidata.
Downstream construction and codes/order are supplied throughout. Preserve
all measured marks, original checks and frozen verdicts. No production
claim. No substitution for the pending four-cell #3078 interaction.

Use service *durations* in ns, from SlotGot to Issued less nested input
waits, DecodeStart to DecodeEnd, and Taken to next ReadWait (reader
turnaround). Model them as fixed, dropping all other work including startup.
Take releases a slot before turnaround. Check ordering and the 32-slot
constraint. Require each computed completion bound to fit the original
timeline at original prices. Also set turnarounds to zero as a sensitivity.

Compute the lower bound at each take from serial issue, single-block
latency, every contiguous suffix's aggregate worker demand divided by
eight and serial consumption. Feed take i back to scan i+window.
Report observed prices, then rescale all scanner durations by one
common factor to equal total decode duration divided by eight.
Compare windows 8, 16, 32, 64, 128 and unlimited. At balance call finite
credit material if the within-real-trace median bound at 32 exceeds
unlimited by >=2 ms and the third smallest difference exceeds 1 ms.
Otherwise retain the numbers only. Contrast a perfectly uniform supply
at the identical total. Repeat with each worker duration shortened by
1/8 at unchanged scanner prices. Report bound differences only. A gap
between lower bounds does not prove a speedup or a wall penalty.
If material, seek a constructive schedule witnessing attainable slack,
otherwise prioritise a separate causal supply test. Keep observations
distinct from prices transplanted into a mathematical model.
