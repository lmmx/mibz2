# Pricing a residual builder for the census-chosen interval cut

- **Investigation:** `grothendieckian-synthesis--interval-cut-residual-builder`
- **Mechanism:** `strip-path-residual-builder`
- **Base:** `origin/master` `f842fa96a5f02583b28dd500013cac532378ccfd`, after the emitter consumer test (#2616).
- **Idea claim taken up:** `interval-cut-residual-builder` (step 2 of the #2616 handoff, priced on the development host first).
- **Earned by:** `research/synthesis/interval-cut-emitter-consumer/`, development verdict BUDGET g = 53 µs per block for `fixed:GF:1:4`.

---

## Frozen registration (written before any builder other than #2616's reference was timed)

### 1. Question

The interval form replaces Open's construction on $L$ (cost $C_0$ per block) by a builder for the residual table of `fixed:GF:1:4`. The builder covers strip-path induction on $I$ plus Open's construction on the residual $D$. It earns its walk saving $g$ only if it costs at most $C_0 + g$ per block. #2616 measured both quantities on this development host. Can a builder that produces the **byte-identical** residual table fit that budget on the same host and cell? If it is clearly over here, the pinned i9 should not spend on the replication or the builder.

### 2. Order, and why it departs from the idea claim

The idea claim orders the i9 consumer replication first and the builder second. The consumer saving is 8% of the walk, and #2616's own estimate of the builder sits at break-even. A builder priced on the host where $C_0$ and $g$ were measured is a cheaper and sharper filter than an i9 run. A STOP here makes the i9 replication moot, because a saving that no builder can pay for has no use. A FIT here licenses both i9 steps, in one cooperative recipe.

### 3. Arms

All arms run inside the research-only `construction::set_substitute` hook (#2616). Under `Mode::Record` each worker first runs Open's own construction, timed by the library as `construct_admitted_ns`. It then calls the builder on the same block in the same thread, and the builder's call is timed with `Instant`.

- **R (`reference`)**: #2616's builder, verbatim (`harness/src/reference.rs`). It expands the column and builds row-indexed LF and run-end arrays over the whole block. It is timed once as a reference, not as a candidate.
- **F (`fast`)**: a builder that works from the run records and the histogram without expanding $L$ or indexing every row. A small sampled row-to-record index serves the strip visits, and the residual $D$ is held as segments. At most three F variants are tried within the budget. A later variant is tried only when an earlier one is within 2× of the budget.
- **N (`none`)**: the hook returns `None` without building. It gives $C_0$ with no builder load beside it, as context only.

**Exactness gate:** in a `verify` run on all blocks, every F variant must return a `Substitute` equal field by field (`m`, `mark`, `bits`, `edges`, `spelling`, `inline16`, `lens`) to R's on every block, including the blocks R declines. Any mismatch voids that variant. Every timed run also checks the reference output SHA-256.

### 4. Measurement and decision rule (frozen)

- Host and cell as #2616: this 4-vCPU development host, pinned `wikidata.bz2` (SHA-256 `82f65ace…9915`, output `3f075e30…cdaf`), 8 requested threads, release build with fat LTO.
- Five processes per arm, three Record passes each. Per pass, $B$ is the builder's mean per built block and $C$ is Open's mean construction per admitted block, both from that pass. A process's value is its median pass ratio $r = B / (C + g)$ with $g = 53$ µs.
- **FIT** if the median $r$ over the five processes is ≤ 1.00. That licenses one cooperative i9 recipe holding both the consumer replication and this builder.
- **STOP** if the median $r$ is > 1.25. The form is clearly over budget even before i9 confirmation of a 7-of-9 saving. Record and stop. The idea claim is closed with this verdict.
- **MARGINAL** in between. The i9 recipe is licensed only if it includes the builder arm.
- The variant with the lowest median $r$ decides. Multiple variants are allowed because each must still meet the same fixed thresholds on the same rule.

### 5. Budget

Four active hours on this host for the builder variants and their screens. No workstation time without a separate cooperative registration. No production path changes. The harness is a separate crate using the `ideal-construction` feature, and it forbids `unsafe`.

---

<!-- RESULTS BELOW -->
