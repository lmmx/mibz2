claim: explore--blood-induction
by: claude-code
outcome: done
evidence: PR #3956; frozen rules at 470d386f and b18a1ef1; research/explorations/blood-induction/README.md, research/explorations/sized-tape/README.md and their results/

**What was asked:** whether Blood (0.0.21, pre-alpha) makes the interval-exchange induction of `eliminate_narrow` easier to optimise and reason about, and then whether a safe-Rust kernel seen on the way fits the existing scratch and pays its full cost.

**What I found:** STOP, on both.
- *Blood, not for speed.* The best straight port, with no unsafe code, is 1.036 of the shipped kernel on 89 held-out blocks (constructor and elimination). Holding the last piece of each order outside the arena as a linear value makes Blood slower (1.025), and the same algorithm is 4% faster in safe Rust.
- *Blood, a little for safety.* It rejects a forgotten write-back of a held piece, which Rust compiles. Neither language rejects a stale read, a wrong order or words joined backwards; an orbit-word oracle does.
- *Arena and tape sized in their types, safe Rust.* Observed at 0.970, unregistered, with its memory free. Registered on 173 new blocks and two builds, it is level: 0.985 to 1.013. Its 1 MiB arena fits `edges` on none of 495 blocks. The size that does fit is 1.029 to 1.055 alone. With allocation, construction, elimination and retries charged in the decoder, no arm is faster in any of eight cells.
- *Method.* Relinking identical machine code moved the kernel's ratio from 0.970 to 0.991. A claim under about 3% on this kernel needs more than one link or alignment.

**What changed:** two research records with their harnesses and raw rows, two scoped dead-end rows, this delta. No `src/`, CI, queue or release change.

**What's next:** nothing. The owner closed the investigation on 24 December 2026: no further Blood, sized-tape or separate-arena experiment, and no i9 run.

**Caveats:** one 4-vCPU VM without hardware counters, Wikidata only. The Blood ratios come from one binary. The decoder cells are noisy (interquartile ranges of 6% to 22%): they show no gain, not equality.

**Incidents:** none

Utility: 1 | Closes one language question and one sizing idea, and prices the relink noise of this kernel's timings.
