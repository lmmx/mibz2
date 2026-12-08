# Pricing a run-record wavefront builder for the census-chosen interval cut

- **Investigation:** `grothendieckian-synthesis--interval-cut-wavefront-builder`
- **Mechanism:** `run-record-wavefront-builder-arm`
- **Idea claim taken up:** `interval-cut-wavefront-builder` (the handoff of `research/synthesis/clock-fibre-wavefront/`, frozen verdict STREAMS for `fixed:GF:1:4`).
- **Base:** `origin/master` `40fdff23fd` (8 December 2026).
- **Draws on (provenance only):** `research/synthesis/clock-fibre-wavefront/` (fibre-order lemma, census), `research/synthesis/interval-cut-residual-builder/` (harness, reference builder, F1, frozen screen), `research/synthesis/fused-interval-cut/` (STOP at ρ = 2.9; exchange rate about 2 ns per removed step).

---

## Frozen registration (written before any wavefront builder code was timed)

### 1. Question

The walked builder F1 (`interval-cut-residual-builder`) produced the byte-identical residual table of `fixed:GF:1:4` but cost 6.51 × (C + g) on this host, about 70 ns per strip visit, and the fused form cost 2.9 × Open (`fused-interval-cut`). The clock-fibre census proved that the level-1 strips over $I = [gf_1, gf_4)$ can instead be acquired floor by floor, in row order, by a stable partition by letter along LF, and measured the floors as dense (0.225 fresh run-record lines per piece, 6.7M pieces held-out).

**Can a builder whose level-1 induction is that wavefront, over the run records, produce the byte-identical residual table within the claim's budget on this host?**

### 2. What is built and what is charged

The arm **W** (`wave`) is a `construction::set_substitute` builder, called exactly like F1, that returns the residual table. Everything from the capped run records to the returned `Substitute` is inside its timer:

- the maximal runs, histogram and per-run LF bases;
- **level 1 by wavefront:** floor 0 is the LF image of $I$ by letter, cut at $lo$ and $hi$; each floor is split at run boundaries, its sub-pieces stably partitioned by letter into the next floor (no merge, sort or gather of rows), cut at $lo$ and $hi$, and the pieces inside $I$ leave as groups;
- the groups' **spellings** (the return words, $S$ + groups bytes), from a piece tree or any other exact means;
- ordering the groups into the reference's token order;
- the residual $D$ (tokens and $LF_D$ on $I$'s rows), and **Open's construction on $D$** (level 2: kept rows = $D$-runs of width ≤ 16 plus the mark, their path words, the dictionary, the mark split), by any exact means;
- per-pass setup and all scratch management.

Scratch buffers may be reused across blocks in a worker thread (as F1 does). Nothing is precomputed across blocks. `unsafe` stays forbidden in the harness.

### 3. Exactness gate

A `verify` run on all 233 Open-route blocks: W must return a `Substitute` equal field by field (`m`, `mark`, `bits`, `edges`, `spelling`, `inline16`, `lens`) to the reference (`reference.rs`, #2616's builder, verbatim) on every block, including blocks the reference declines. Any mismatch voids that variant. Every timed pass also checks the decoder's output SHA-256. The wavefront's level-1 groups were already shown equal to `cut_census.cpp::induce` on every block (clock-fibre C2); this gate checks the whole table.

### 4. Measurement and decision rule (frozen; identical to `interval-cut-residual-builder` §4)

- This 4-vCPU development host, pinned `wikidata.bz2` (SHA-256 `82f65ace…9915`, output `3f075e30…cdaf`), 8 requested threads (at 1, 2 or 4 threads no block takes the Open route here), release build with fat LTO, `Mode::Record`.
- Five processes per arm, three Record passes each, arms alternating with `none`. Per pass, $B$ is the builder's mean per built block and $C$ is Open's mean construction per admitted block in the same pass. A process's value is its median pass ratio $r = B / (C + g)$, $g$ = 53 µs (#2616's development figure).
- **FIT** if the median $r$ over five processes is ≤ 1.00: one cooperative i9 recipe for the builder arm against 812.1 µs per block (C0 + g there) is licensed, reporting more than one concurrency (`docs/journal/2026-12-08-harnessing-the-convergence.md`).
- **STOP** if the median $r$ > 1.25 (the claim's stop test). Recorded as a scoped dead-end; no i9 time.
- **MARGINAL** in between: the i9 recipe is licensed only with the builder arm in it.
- At most **three** W variants enter the screen; the lowest median $r$ decides, each under the same fixed thresholds. Development iteration uses a single-threaded replay of the blocks' run records (`bench` arm) and is exploratory: it decides nothing and is reported only as attribution.

### 5. Diagnostics (reported, not decisive)

Per block: runs, pieces $W$, sub-pieces (appends), passes, groups, spelling bytes, $D$ segments, level-2 work, $m$; and the single-threaded replay's per-phase time (runs, level 1, spelling, $D$, level 2 and dictionary), set beside the per-piece bar of about 10.8 ns (i9) from the claim.

### 6. Budget

One session (about five active hours on this host). No workstation time without a separate cooperative registration. No production path change: the harness is a separate crate on the `ideal-construction` feature.

---

<!-- RESULTS BELOW -->
