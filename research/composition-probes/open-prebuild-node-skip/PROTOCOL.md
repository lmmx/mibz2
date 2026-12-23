# Pre-construction Node and Link Skipping in Open (`open-prebuild-node-skip`)

- **Investigation:** `decoder-composition--open-prebuild-node-skip`
- **Mechanisms:** `gap-overlap-and-direct-exit-node-skip`, `paired-gap-prebuild-pruned-induction`
- **Base / Control pin:** `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b` (`origin/master`, integrated #3612 Qbase deferred-tour direct contiguous route)
- **Draws on:**
  - `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b:research/composition-probes/qbase-wall-budget` (#3622 wall budget)
  - `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b:src/open/endpoint/out_scratch_flat.rs`
  - `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b:src/open.rs`
  - `c813435830862f0e54c1d60e603efb6d2aff0bab:research/composition-probes/paired-gap-endpoint` (#3449 paired-gap endpoint)

## Question

After the deferred interval tour (#3604 / #3612), #3622 showed that the Wikidata ×4 wall is set by total worker work (~2.0 ns/B on the VM; ~1.75 core-ns/B on the i9), not by scheduler/placement idle (≤ 3.7% at W=10). Open's temporary map construction and walk account for ~40% of total work:
- Open first pass (`construct_first_slot8`): ~10% (0.20 ns/B)
- Induction (`induced_out_scratch_flat_with`): ~17% (0.34 ns/B = 0.06 node build + 0.20 elimination + 0.007 bottom + 0.07 sealing)
- Link wiring (`wire_fwd_edges`): ~5% (0.10 ns/B)
- Deferred tour chase (`Program::record`): ~8% (0.16 ns/B)

Prior endpoint refinements (#3449 paired-gap, #3472 terminal-pop, #3495 dual-terminal-discharge) all construct every strip node and every A-gap / B-gap node and execute every Rauzy-Veech elimination step across `[0, n)`.

**Question:** Can a pre-construction structural rule — computed from the sorted domain strips $D$ (`strips_raw`) and image strips $I$ (`image_order`) *before* allocating or linking Open's endpoint nodes (or wiring links) — skip creating a large fraction of nodes, elimination steps, and/or links so that **discovery + construction + delivery together** become faster on real Wikidata ×4 through the full-buffer Rust `decode_parallel` direct contiguous route?

## Candidate Pre-construction Rules

Let $D = \bigsqcup_{i=0}^{ns-1} [f_i, f_i + w_i)$ be the thick-strip domain union and $I = \bigsqcup_{i=0}^{ns-1} [t_i, t_i + w_i)$ be the thick-strip image union inside $[0, n)$, with retained rows $R = [0, n) \setminus D$ (A-gaps, mass $m$) and retained targets $B = [0, n) \setminus I$ (B-gaps, mass $m$).

1. **Rule R1 — Disjoint Gap-Overlap Excision ($E_0 = R \cap B$):**
   Every coordinate $x \in E_0 = [0, n) \setminus (D \cup I)$ lies simultaneously in an A-gap and a B-gap, disjoint from every thick strip's domain and image. Its first return to $R$ is the identity ($x \mapsto x$, empty word $\varepsilon$, literal byte $a$). Under the monotone compression $\phi: [0, n) \setminus E_0 \to [0, n - |E_0|)$, every thick strip preserves its exact width and relative domain/image mapping. Excising $E_0$ in a single linear two-pointer merge of $D$ and $I$ before node creation removes $E_0$'s gap mass, nodes, elimination steps, bottom assignment, and `FlatSlice`/dictionary sealing work.
2. **Rule R2 — Direct-Exit and Isolated 1-Step Strip Contraction:**
   In the same linear two-pointer sweep of $D$ and $I$, any thick strip $s_i$ whose entire image lies in $I \setminus D$ exits immediately to $R$ at known retained rank `ret_rank(t_i)`; any isolated 1-step strip whose domain also lies in $D \setminus I$ (and image in $I \setminus D$) is entered directly from a B-gap and exits directly to an A-gap with 2-byte word `[s_i.byte, a]`, requiring zero endpoint nodes and zero elimination steps. More generally, any strip whose image lies wholly in $I \setminus D$ (or domain wholly in $D \setminus I$) can be pre-contracted into a terminal-word node before elimination.
3. **Rule R3 — Composition with `#3449` Paired-Gap (`hole.rs`) and Pre-wiring Link-Skip Audit:**
   - Test pre-construction pruning both on shipped `out_scratch_flat` and composed with `#3449`'s paired-gap `hole.rs` (4-word `GNode`, single moving hole, single reverse release).
   - Audit in Stage 0 whether a pre-wiring rule can skip creating `edges[0..m]` links for any structurally identified subset of $R$ without incurring elimination blowup (`dead-ends.tsv:139`).

## Control, Contract, and Measurement Protocol

- **Control:** Unchanged Qbase staged from `c85b6d2c5c5f5e6e7720d2f20b9782c45a4c2f7b` calling `placed::contiguous::budget::attempt_budget` with exact fallback to `decode_parallel_shaped` on refusal (identical to `budget.rs::probe` and #3622, because `pool_workers_here` declines on this 4-vCPU VM). Production `src/` in this repository is never modified.
- **Workload:** Canonical `corpora/wikidata.bz2` (SHA-256 `82f65ace...9915` per `bench/wikidata.json`) ×4 concatenated in memory (838,800,784 B, 932 deferred-tour Open blocks + 792 small blocks).
- **Exactness and Malformed-Input Parity (required before any timing):**
  - Byte-for-byte identity with `mibz2::decode` on Wikidata ×4 (all 838,800,784 B) and on every individual Open block.
  - Exactness on synthetic edge cases: spirals (`widest > CERTIFIED_WIDTH`), `Wide` vs `Narrow` node regimes, `FlatSlice` overflow fallback, empty/tiny/single-strip blocks, multi-stream concatenations.
  - Malformed-input parity: truncated streams, bit-flipped headers/CRCs/data, over-limit refusals must produce identical `None` / `ErrorKind` behaviour via exact fallback.
- **Locking and Timing Discipline:**
  - Hold `/tmp/mibz2-antigravity-1001-heavy.lock` (`flock`) across every heavy `cargo build` and every complete matched timing run.
  - Interleaved paired rounds (alternating arm order per round, warm-up discarded, ≥ 10 paired rounds) at both `W = 1` and `W = 4` workers on Wikidata ×4.
  - Charge discovery, pruning, node build, elimination, sealing, wiring, fallback, chase, spelling, and CRC together in both the component ledger and the complete `decode_parallel` call wall & CPU time (`user + sys`, peak RSS).

## Frozen Decision Rules (Registered Before Any Data)

1. **Stage 0 Structural Viability Bar (untimed census on all 233 Wikidata Open blocks):**
   Proceed to full prototype implementation only if a pre-construction rule removes **≥ 25% of Open endpoint nodes OR ≥ 25% of elimination steps OR ≥ 20% of wired links** on real Wikidata blocks without inflating surviving bands/nodes. Otherwise record **DECISIVE STOP (STRUCTURAL)** with exact census accounting.
2. **Stage 2 Paid Performance Bar (matched VM Wikidata ×4, W = 4 primary, W = 1 diagnostic):**
   - **ADVANCE (Working Prototype):** Complete `decode_parallel` Wikidata ×4 paired geometric ratio (candidate / control) has **95% CI upper bound ≤ 0.985** at W = 4 AND **≤ 0.985** at W = 1, with component stage (discovery + induction + sealing + wiring) reduced by ≥ 15%, peak RSS ratio ≤ 1.02, and zero exactness/malformed regressions.
   - **COMPONENT-ONLY / MARGINAL:** Component stage (discovery + induction + sealing) improves by ≥ 10% (95% CI upper bound ≤ 0.90) with real core-ms removed, while complete W = 4 call ratio crosses 0.985 (e.g. `0.985..1.005`) -> deliver working exact prototype, honest full-decoder accounting, and smallest justified next experiment.
   - **DECISIVE STOP (PAID-COST):** Discovery + pruning overhead absorbs the removed work (component stage ratio ≥ 0.98 or complete W = 4 call ratio ≥ 1.00 with CI lower ≥ 0.995) -> stop cleanly and report exact work removed vs cost paid.

## Finite Budget

- VM-only investigation: ≤ 45 minutes total wall time, ≤ 15 cargo builds, ≤ 20 timed paired rounds.
- Zero i9 workstation spend, zero queue entries, zero production `src/` edits, leave 0.5.33 release untouched.
