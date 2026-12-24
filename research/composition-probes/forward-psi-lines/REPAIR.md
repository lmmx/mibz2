# Stop the first relay and bound the final design

First paid implementation 5e8099b344be98e5fc4f6a82131b901c1dad6b1f. [All paired decisions](results/relay-paid.txt). Storage, eligibility and correctness passed, including the three oversized direct cases. The walk itself is promising on journal text, 0.788 [0.666, 0.932] of current CPU. With the builder the ratio rises to 0.991 [0.760, 1.292]. On e, C is 2.276 times stock, E is 0.925 and C + E is 1.248 [1.073, 1.453]. This misses 1.10, so no streaming panel on that build. Pattern is a guard, joint 1.025. Never compare the absolute times across experiments.

## What is still removable

The 32-lane [inner loop](results/relay-loop.txt) in the measured binary is the single backedge from 8e783 to 8db40. It contains 654 static instructions per offset, 96 halfword loads, 32 software prefetches and 114 references to the stack pointer. The two independent operands compiled into **three** table loads. Each target address is doubled and masked and the high and low parts of the header are loaded separately, shifted, combined and shifted again. The read bank also keeps several labels, addresses and prefetch targets live at once. This can be changed at the source. Counts are from the linked binary and say nothing by themselves about hardware cycles or miss rates.

The 20.44 instructions per row here compare with a target of about 12. A drop of eight instructions is over 39% of the static work in that loop. A 25% reduction in E would require much of that to translate to CPU time. It is an optimistic screen. With C held fixed even a 22% reduction in E would suffice on e. [Reprice the pairs](repair_price.py) with 0.10 ns per row **added** to C to generate monotone address strips and no credit for the other constructor savings. With a 25% E reduction, the joint targets are 0.878 and 1.095. With none they are 1.009 and 1.271. See the [arithmetic](results/repair-price.txt).

## Freeze the final replacement

Use two-byte arrays with explicit little-endian interpretation. Load the aligned header as a single four-byte window, issue each lane's reads, byte, next address and hint together, and use a common batch function for the full and drain phases. Keep all 32 lanes, the 30-step transfers and the same two-stage exits. Aim to remove one table load per row and the split header reconstruction, and to shorten the live ranges. Inspect the binary before measurement. No unroll or parameter search.

The first [scatter](results/relay-scatter.txt) also branches into a split-record loop on a long record or F intersection. The remaining room, label and record width are coupled on every step. Instead generate one dense strip of local physical labels for the entire source tile. These are at most 49,278 positions because of the 126-row overhang. This replaces the reusable generic ramp in the same space. The record loop can then issue one unconditional eight-code copy and continue only if the end has not been reached. Keep exact counters, letter gaps, in-place expansion, refusal behavior and all charges. Test the two changes together for their measured joint benefit, without claiming causal separation.

The [original criteria](REGISTER.md) bind. Any mismatch must be fixed and the checks repeated before measuring. This is the last paid design, regardless of the result. Retain the reserved panel, with no held tuning.
