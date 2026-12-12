# Inverse design from bulk writes, bounded boundary actions, and few dependent reads: the Flat-Tape Strip-Transport Atlas

- **Investigation:** `grothendieckian-synthesis--bulk-write-inverse-design`
- **Mechanism:** `backward-bulk-write-flat-slice-atlas`
- **Session:** `b6912f41ffb7`
- **Frozen protocol base:** `origin/master` `314b525d21c61f6892bd2a55404840293f13c6b5` (frozen on 12 December 2026 before any checker code or corpus measurement).
- **Draws on (provenance only):**
  - `326bdb12618d252330d3ecc4d7080ab5060f3c8b:research/foundations/two-stacks/README.md` (two weighted stacks, Level-0 right-end F/B pseudoforests, path grammar)
  - `db7b759fceecaff8300cf7c4653be33f90127058:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0617-independent-solitary-side.md` (solitary-side substitution)
  - `13e405deff17bf2715dbf04cb3315a8a421fbe77:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0629-independent-all-orders.md` (all-orders $n-1$ product obstruction on primitive fixed alphabet, contiguous-slice wide word)
  - `c9db372ceeb9cd22243159718700b5cec4397d7a:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0721-independent-positive.md` (positive vertex-gauge reweighting lower bound $30.32\text{M} > 26.57\text{M}$)
  - `7f0f274ba071566975780c1eaa61e3af0d83e7ae:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0535-independent-disclosure-order.md` (incremental disclosure order and gap-record join price)
  - `docs/journal/2026-12-12-swarm-choices-after-persistent.md` (Entry Point 4: inverse design from the desired output computation)

---

## Frozen pre-data protocol

### 1. Question

Rather than starting from a grammar (straight-line program, path grammar, solitary-side product rules) or from Open's thin-run retained-row table (`LIMIT = 16`, unshared spelling dictionary), work strictly **backward** from the cheapest conceivable useful output evaluator on a word-RAM / SIMD machine:

- **Bulk writes:** contiguous spans written directly into output memory (`memcpy` / wide vector store) at **depth 1** (no recursive rule expansion, no dynamic stack, no reverse-prefix reconstruction);
- **Bounded boundary actions:** $O(1)$ arithmetic per emitted span to locate its source slice, length, and next boundary;
- **Minimal dependent reads:** bounding *total* dependent reads across both construction and output evaluation.

We ask four coupled questions:

1. **Universal factorization & sharp backward obstructions (Form a + c):**
   - What exact factorization governs *every* depth-1 bulk-write decoder of the inverse BWT orbit $S[0..n)$, without assuming a grammar or Open's kept set?
   - What exact mathematical obstructions bound the three possible depth-1 bulk-write primitives (inline literal, static flat-donor slice, causal output self-copy):
     - **(2a) Static flat-donor product lower bound:** $M \cdot D_{\max} \ge n$ (separating static flat-donor depth-1 programs from causal self-copies / grammars on Sturmian/Fibonacci words);
     - **(2b) Once-used $2\times$ write-traffic law:** unique bytes cannot gain from a flat donor buffer;
     - **(2c) Single-sweep streaming dependent-read conservation on width-1 orbits:** what exactly a zero-dependent-read lockstep L/F sweep observes at row $i$ (`L[i], LF(i), F[i], Psi(i)`), and why no $k$-step jump ($k \ge 2$) indexed by start row can be obtained on width-1 chains without $\ge 1$ non-sequential scatter/gather/sort pass per width-1 row.
2. **Cheapest sufficient observation & the Flat-Tape Strip-Transport Atlas (Form d):**
   - Starting solely from the cheapest zero-dependent-read observation of the run exchange — the single monotone lockstep overlay of L-order and F-order — define the **Flat-Tape Strip-Transport Atlas** $\mathcal{A} = (\texttt{tape\_F}, \texttt{tape\_B}, \mathcal{E})$:
     - Assign overlaps by the right-end ownership rule (`326bdb12`) to obtain the forward and backward functional graphs (pseudoforests) $G_F, G_B$ on the $R$ single-byte wires;
     - Decompose $G_F$ into heavy paths (plus doubled cycles) written contiguously in forward order into `tape_F` ($\le 2R$ literal bytes);
     - Decompose $G_B$ into heavy paths (plus doubled cycles) written contiguously in **reverse state order** (= exact output byte order!) into `tape_B` ($\le 2R$ literal bytes);
     - Express every Level-0 F-leg and B-leg as a bounded sequence of contiguous `memcpy` slices directly from `tape_F` and `tape_B` — **eliminating** path-grammar recursion, backward reversal, the packed `Reader<8>` prefix/unary-skip tables, and Open's unshared band-word duplication for every Level-0 journey.
   - Determine **how much** of a block resolves at depth 1 (Level 0 alone), how many heavy-path slices each leg needs (1-slice fraction, mean, max), and how the residual above Level 0 behaves under:
     - **(i) Pure Depth-1 Flat-Slice Closure** (materializing only the post-Level-0 residual reports into an auxiliary flat tape `tape_hi` so 100% of output actions are depth-1 flat `memcpy`s), and
     - **(ii) Adaptive / Width-Threshold Boundary Sets** ($t \in \{0, 1, 2, 4, 8, 16\}$ and Level-0-origin / depth-1-resolved boundary cuts), tracing the exact Pareto frontier $(M, |D|, \text{slices}, \text{dependent reads})$ without assuming Open's fixed $t = 16$.
3. **Executable verification on obstructions and pinned Wikidata blocks:**
   - Verify exact byte-for-byte + CRC reconstruction on exhaustive small columns, the `13e405de` all-orders solitary-side obstruction family, and all 431 pinned Wikidata blocks (233 large blocks = `209,697,662` inverse bytes; `117` training + `116` held-out).
4. **Honest elimination accounting:**
   - For every mechanism, name the exact operation, pass, or intermediate representation made unnecessary, and strictly distinguish **genuine elimination** from **moving**, **deferring**, or **sharing** cost.

### 2. Material drawn on (exact paths and pins)

- `research/foundations/two-stacks/{README.md,data.hpp,stacks.hpp,stack_read.hpp,decode.cpp}` at `314b525d21c61f6892bd2a55404840293f13c6b5` (originally `326bdb12618d252330d3ecc4d7080ab5060f3c8b`).
- `research/foundations/connection-halving/entropy.rs` at `314b525d21c61f6892bd2a55404840293f13c6b5`.
- `docs/journal/2026-12-08-exchange/interventions/2026-12-12-{0535-independent-disclosure-order,0617-independent-solitary-side,0629-independent-all-orders,0713-foundations-two-stacks,0721-independent-positive,0820-foundations-retime}.md` at `314b525d21c61f6892bd2a55404840293f13c6b5`.
- Prior synthesis baselines (Prior-Attempt Rule):
  - `research/synthesis/open-residual-run-floor/README.md` (width-1 residual floor, GUIDs at 1.18 B/visit);
  - `research/synthesis/residual-frontier-evaluation/README.md` (Proposition C read–write conflict);
  - `research/synthesis/walk-oracle-exchange-rate/README.md` (exchange rate per removed walk step);
  - `frontier/atlas/products/2026-12-06-long-chain-global-certificate.md` ($\Phi$-phrase certificate cost);
  - `src/open.rs` (`LIMIT = 16`, `26,567,581` retained rows, `827,858` reports, `12,072,613` B unshared spelling).
- Pinned Wikidata corpus: `bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `windows/wikidata-20261019`, assembled `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks; 233 large blocks with $n > 500{,}000$, split `train[0..117]` and `heldout[117..233]`).

### 3. Checks that will establish the result (frozen)

- **C1 (Exhaustive small & adversarial oracle check, ASan + UBSan):**
  - Every binary column $n \le 10$ ($2^{11}-2 = 2{,}046$ columns, every mark $p \in [0, n)$), every ternary column $n \le 6$ ($3^7 - 3$ columns), 500 random multi-alphabet columns ($n \in [20, 200]$, $\sigma \in [2, 32]$), and long feedback cycles ($n = 100{,}000$), across thresholds $t \in \{0, 1, 2, 4, 16\}$: **0 byte mismatches** against dense `LF` oracle, **0 ASan/UBSan errors**.
- **C2 (Obstruction & `13e405de` all-orders witness verification):**
  - Exhaustive verification of the static flat-donor bound $M \cdot D_{\max} \ge n$ on Fibonacci words $F_k$ ($k \le 28$).
  - Constructive verification of `13e405de`'s primitive 11-symbol family ($k = 1 + 2^{4h+2}$, $h = 1, 2, 3$) and a 79-symbol $n \approx 900\text{K}$ instance: verify exact single-cycle BWT, confirm $\ge km$ solitary-side products for every order, and verify our Flat-Tape Atlas decodes it byte-for-byte at **depth 1** with $|T_F| + |T_B| = O(\sqrt{n})$, actions $M = O(\sqrt{n})$, and exact slice count per action.
- **C3 (Pinned 431-block / 233-large-block Wikidata decode & Pareto census):**
  - Exact byte-for-byte match against `bzip2 -dc` on all **431/431** blocks at $t \in \{0, 1, 4, 8, 16\}$ for the Flat-Tape Strip-Transport decoder (both pure depth-1 hybrid with materialized higher-level flat tape and multi-level flat-tape-accelerated execution).
  - Exact reporting on `train[0..117]`, `heldout[117..233]`, and pooled `233` large blocks of:
    1. Flat donor tape bytes (`|tape_F|`, `|tape_B|`, `|tape_hi|`) vs Open's unshared spelling (`12,072,613` B at $t=16$);
    2. Fraction of reports and output bytes resolved at Level 0 (pure depth-1, zero higher-level recursion);
    3. Heavy-path slice distribution per F-leg and B-leg (1-slice %, mean slices/leg, max slices/leg, total bulk `memcpy` calls, bytes/slice);
    4. Exact comparison against `two-stacks` (`Reader<8>` write units / inner iterations / rule calls) and `Open` (`26,567,581` visits, `827,858` reports, `12,072,613` B spelling);
    5. Adaptive boundary-set comparison: stopping at Level-0 origins vs width thresholds $t \in \{0, 1, 2, 4, 8, 16\}$ vs depth-1-resolved cuts (keeping only unresolved higher-level slots as boundaries!), measuring exact $(M, |D|, \text{slices}, \text{dependent reads})$.
- **C4 (Prior-Attempt & Elimination Audit):**
  - Explicit table naming every eliminated, moved, deferred, or shared operation/pass/representation; explicit citations of prior attempts (`open-residual-run-floor`, `residual-frontier-evaluation`, `long-chain-global-certificate`, `two-stacks`, `solitary-side`, `positive reweighting`, `incremental disclosure`).

### 4. Finite effort budget

- Within the current 2-hour session lease (`2026-12-12T10:47:59Z`).
- Local CPU only (C++20 `-O3` / `-fsanitize=address,undefined` and Python 3.12).
- No changes to `src/`, `bench/`, or the workstation queue. No hardware speed claims; counts, byte volumes, slice counts, and structural theorems only.

---

*Status: protocol frozen; execution and proofs follow below.*
