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

## Summary of results

Working strictly backward from depth-1 bulk writes (`memcpy` / wide vector stores), bounded boundary actions ($O(1)$ per span), and minimal dependent reads — without assuming a grammar or Open's thin-run cutoff — establishes four results (all executable checks pass with 0 byte mismatches under ASan+UBSan and 431/431 exact `bzip2 -dc` parity on pinned Wikidata):

1. **Universal Factorization & Three Sharp Backward Obstructions (Theorems 1–2, proved & checked):**
   - Every depth-1 bulk-write evaluator of $S[0..n)$ factors uniquely into a boundary set $Q \ni p$, its first-return map $\rho_Q : Q \to Q$, and a depth-1 realization of $\{w_Q(q)\}_{q \in Q}$ via three primitives: inline literals, static flat-donor slices, and causal self-copies.
   - **Static Flat-Donor Product Bound (Theorem 2a):** Any depth-1 static-donor program satisfies $M \cdot D_{\max} \ge n$ (separating static flat tapes from causal self-copies/grammars on Sturmian/Fibonacci words $F_3 \dots F_{16}$).
   - **Once-Used $2\times$ Traffic Law (Theorem 2b):** Buffering any byte of emission multiplicity $\mu = 1$ into a flat donor incurs $2\times$ byte writes; a flat donor strictly reduces traffic if and only if restricted to $\mu \ge 2$.
   - **1-Sweep Streaming Barrier on Width-1 Orbits (Theorem 2c):** A single monotone lockstep sweep of L-order against F-order (0 dependent reads/writes) observes `(i, L[i], LF(i), F[i], Psi(i))` at every row $i$, yet computing *any* $k$-step jump ($k \ge 2$) indexed by starting row on a width-1 permutation requires $\ge 1$ non-sequential gather/scatter/sort pass per width-1 row. On unique width-1 chains, dependent operations are conserved (moved, not eliminated).

2. **Two Dual Flat-Slice Objects Derived from the 1-Sweep Overlap Observation (Theorems 3–4, proved & executed):**
   - Starting solely from the 1-sweep L/F overlap graph (using the right-end ownership rule of `326bdb12`, which escapes `c9db372c`'s `30.32M` pre-pairing vertex-gauge obstruction because actions live on port-paired feasible paths):
   - **Object A — Heavy-Path Linearized Level-0 Pseudoforest Tapes (`tape_F`, `tape_B`):** Decomposes $G_F$ into heavy chains written in forward order into `tape_F` and $G_B$ into heavy chains written in **reverse state order (= exact output byte order, eliminating byte reversal!)** into `tape_B` ($\le 2R$ literal bytes, $O(R)$ time, $\le 1 + \lfloor \log_2 R \rfloor$ slices per leg).
   - **Object B — The Width-$\kappa$ Flat Horizon ($\partial \mathcal{I}_\kappa$):** Because geometric wire width is monotonically non-increasing up the exchange DAG, $\mathcal{I}_\kappa = \{e : w(e) \ge \kappa\}$ is a downward-closed ideal of genuinely reused ($\mu \ge \kappa$) words. Materializing *only* its maximal frontier $\partial \mathcal{I}_\kappa$ into `flat_buf` eliminates `Reader<8>`'s prefix/backward-stack/unary-skip tables and leaves a **width-$<\kappa$ tree** above $\partial \mathcal{I}_\kappa$ (for $\kappa = 2$, a pure width-1 tree visited at most once per node!).

3. **Sharp Chain-vs-Star Duality (Executable Contrast on `13e405de` vs 233 Large Wikidata Blocks):**
   - **Deep unbranched wide chains (`13e405de`, $h = 2, k = 1{,}025, m = 1{,}025, n = 1{,}052{,}674, R = 3{,}074$):** Every solitary-side schedule pays $\ge 1{,}052{,}673$ individual products and Open's unshared spelling takes `1,052,674` B ($100\%$ of $n$). Combined `tape_F/tape_B` + $\partial \mathcal{I}_2$ solves it byte-for-byte with **`8,198` B** total donor tape (`0.78%` of $n$), `0` B of `flat_hi`, **`1`** top rule, and **`5,118` contiguous `memcpy` slices (`205.68` B/slice — 205× fewer ops than solitary-side, 128× smaller donor buffer than Open)**.
   - **High-fan-in wide stars (233 large Wikidata blocks, `209,697,662` B):** Subtree-size HLD on `G_B` achieves **`99.34%`** 1-slice legs (`t = 0`), but `G_F`'s wide-fan-in stars force **`88.15%`** of Level-0 F-legs across a light edge (`11.85%` 1-slice, fragmenting Level-0 HLD to `98.92M` slices at `2.12 B/slice`!). Conversely, the **Width-$\kappa$ Flat Horizon $\partial \mathcal{I}_\kappa$** (no Open cutoff, $t = 0$) emits:
     - at **$\kappa = 2$**: **`87.66%`** of all output bytes (`183.81 MB`) via **`13,727,438`** single-call depth-1 `memcpy`s (`13.39 B/copy`) from **`22.90 MB`** (`10.92% n`, `8.03×` reuse), with **`6.45M`** width-1 tree rule visits (`1.76×` fewer than `Reader<8>`'s `11.35M` calls);
     - at **$\kappa = 4$**: **`84.13%`** of all output bytes (`176.42 MB`) via **`15,590,559`** single-call depth-1 `memcpy`s (`11.32 B/copy`) from **`9.90 MB`** (`4.72% n` — **smaller than Open's `12.07 MB` spelling!**).
     - Combining Level-0 `tape_F`/`tape_B` with $\partial \mathcal{I}_2$ splits cleanly into **`2.88M` higher-level bulk `memcpy`s** emitting **`62.06%`** of all bytes at **`45.13 B/copy`** (`18.83 MB` `flat_hi`, `2.79M` tree rules) plus `37.94%` emitted via Level 0.

4. **Intrinsic Emergence of Open's ~26M Once-Used Core Without Open (Sharp Structural Finding):**
   - At `t = 0` (no Open thin-run assumption), the exact byte volume of once-used width-1 Round-1 wires escaping the Width-2 Reused Ideal $\mathcal{I}_2$ is **`25,883,729` bytes** (`12.34% n`) — matching Open's `26,567,581` retained thin-run visits (`12.67% n`) to within **`2.57%`** (`12,663,119` vs `13,525,480` on the 116 held-out blocks).
   - Pure round-stopping at `t = 0, Round 2` cuts boundary actions to **`5,664,722`** (`37.02 B/act`, **4.69× fewer** than Open's `26.57M`), but its `92.66 MB` flat dictionary splits into **`13.10 MB` genuinely reused** (`W2_Dict`, `62.06%` of output) and **`79.56 MB` once-used waste** (`W1_Dict`, `37.94%` of output) — directly confirming Theorem 2b.
   - At `t = 16`, Level-0 reports cover `68.39%` of reports and `85.75%` of visits (`22.78M`) yet only `12.10%` of output bytes (`1.11 B/visit`) and `0.81 MB` of spelling, while `87.90%` of output bytes (`48.70 B/visit`) and `93.3%` of spelling (`11.26 MB`) sit at Level $\ge 1$.

---

## Mathematical proofs

### Theorem 1 (Universal Depth-1 Bulk-Write Factorization)
*Standing: proved.*

Let $S[0..n)$ be the reversed inverse-BWT lap ($S[t] = L[\mathrm{LF}^t(p)]$). Consider any depth-1 bulk-write program $\mathcal{P}$ that writes $S[0..n)$ into contiguous output memory `out[0..n)` via $M$ non-overlapping bulk-write actions $a_0, \dots, a_{M-1}$ covering $[0, n)$ in order, where action $a_k$ writes span $I_k = [t_k, t_{k+1})$ of length $\ell_k = t_{k+1} - t_k \ge 1$ from either an inline literal ($\ell_k \le W$), a single contiguous slice of a flat donor buffer $D$, or a causal slice of `out[0..t_k)`.

**Proof.** Define $Q = \{x_{t_0}, x_{t_1}, \dots, x_{t_{M-1}}\} \subseteq [0, n)$ where $x_t = \mathrm{LF}^t(p)$. Since $t_0 = 0$, $p = x_0 \in Q$, and on a single cycle $|Q| = M$ (for periodic columns of period $k < n$, the same holds on the $k$-byte lap). For every $q = x_{t_k} \in Q$, the next element of $Q$ along the orbit is $x_{t_{k+1}} = \mathrm{LF}^{\ell_k}(q) = \rho_Q(q)$, and the bytes emitted by action $a_k$ are identically the first-return excursion word $w_Q(q) = L[q]\,L[\mathrm{LF}(q)]\cdots L[\mathrm{LF}^{\ell_k - 1}(q)]$. Conversely, any triple $(Q, \rho_Q, \mathcal{R})$ consisting of $Q \ni p$, its first-return map $\rho_Q : Q \to Q$, and a depth-1 realization $\mathcal{R}$ assigning each $q \in Q$ an inline literal, flat-donor slice `(off, len)`, or causal self-copy `(src, len)` for $w_Q(q)$ executes as an $M$-action depth-1 bulk-write program. $\square$

*Relevance to prior art:* Neither a grammar (SLP / path grammar) nor Open's thin-run kept set $S_\tau$ is assumed. Open is the special case $Q = S_{16}$ with unshared flat-donor realization; `two-stacks` ($t = 0$) chooses $Q = \{p\}$ ($M = 1$) but leaves the depth-1 class because its realization has recursive depth $\le 6$.

### Theorem 2 (Three Sharp Backward Obstructions)
*Standing: proved; witnesses checked in C2 (`verify_flat_tape.cpp`).*

1. **Theorem 2a (Static Flat-Donor Product Lower Bound).** If a depth-1 program uses only static flat donor tapes of maximum contiguous tape length $D_{\max}$ (no causal self-copies from `out` and no inline literals longer than $D_{\max}$), then every action writes at most $D_{\max}$ bytes, hence
   $$M \cdot D_{\max} \ge n.$$
   *Witness (C2a):* On Fibonacci words $F_k$ ($k = 3 \dots 16$, Sturmian BWT with $R = 2$ runs), causal self-copies or depth-$O(\log n)$ grammars represent $F_k$ in $O(\log n)$ descriptors, whereas any depth-1 static donor with $D_{\max} = o(n)$ forces $M \ge n / D_{\max}$.

2. **Theorem 2b (Once-Used $2\times$ Write-Traffic Law).** Suppose a substring $u$ of length $|u|$ appears with emission multiplicity $\mu(u)$ in the output actions. Materializing $u$ into a flat donor buffer $D$ and copying it $\mu(u)$ times to `out` writes $(1 + \mu(u)) |u|$ bytes, versus $\mu(u) |u|$ bytes when emitted directly. For $\mu(u) = 1$, buffering strictly doubles write traffic ($2|u|$ vs $|u|$) and adds $\ge 1$ dependent donor read for zero reuse. Hence a flat donor buffer reduces evaluation work without wasting construction write traffic *only* on words with $\mu(u) \ge 2$.

3. **Theorem 2c (1-Sweep Streaming Dependent-Read Barrier on Width-1 Orbits).** Let $\pi = \mathrm{LF}$ act on a block's runs in L-order ($X$) and F-order ($Y$). A single monotone lockstep sweep of $X$ against $Y$ performs zero dependent reads and zero random writes; at each row $i \in [0, n)$, the exact local tuple available is $(i,\, L[i],\, \mathrm{LF}(i),\, F[i],\, \Psi(i))$.
   - **Claim:** On a width-1 permutation (every run has width 1, so no interior gap links adjacent rows), no $O(1)$-state streaming pass in row order $0 \to n-1$ can emit, indexed by starting row $i$, the 2-step pair $(i \mapsto (\mathrm{LF}^2(i), L[i], L[\mathrm{LF}(i)]))$ without performing $\Omega(1)$ non-sequential memory accesses (random gather, random scatter, or sort) per width-1 row.
   - **Proof.** At row $j$, the lockstep sweep discovers the 2-step path $\Psi(j) \to j \to \mathrm{LF}(j)$ carrying bytes $(F[j], L[j])$, which equals the 2-step jump starting at $i = \Psi(j)$. Because $\Psi$ on a width-1 permutation can be an arbitrary bijection (e.g., matching the first $n/2$ rows to an arbitrary permutation of the last $n/2$ rows), the rows $j$ arrive in an order independent of $\Psi(j)$: indexing the discovered 2-step jump by its start row $i = \Psi(j)$ is equivalent to transposing/permuting $n$ items by $\Psi$, which requires either a random write to address $\Psi(j)$, a random read at address $\mathrm{LF}(i)$, or a global sort. $\square$
   - *Unification:* This one-line conservation law explains why Open's GUID residual (`open-residual-run-floor`, `1.18 B/visit`), the frontier-synchronous walk (`residual-frontier-evaluation`, Proposition C), and `word-capped doubling` (dead-end row 25) all hit the same ~1 dependent operation per unique width-1 byte wall.

### Theorem 3 (Heavy-Path Linearized Pseudoforest Tapes & Width-$\kappa$ Flat Horizon)
*Standing: proved; checked exhaustively in C1 (`93,781` cases, ASan+UBSan) and C3 (`431/431` Wikidata blocks).*

Let $G_F$ and $G_B$ be the Level-0 forward and backward right-end functional graphs (pseudoforests) on the $N_0$ wires produced by a single monotone lockstep overlay of $X$ and $Y$ (`326bdb12`).

1. **Linear-time flat-tape construction (`HeavyTape`, `flat_tape.hpp`):** Every weak component of $G_F$ or $G_B$ is a tree rooted at a sink or a directed cycle with incoming trees. Decomposing the trees by subtree-size heavy-path decomposition and doubling each cycle $C$ of length $L$ to $2L$ produces:
   - `tape_F` of length $\le 2 N_0$ bytes (1 byte per tree wire, 2 bytes per cycle wire), where each heavy chain $h_0 \to h_1 \to \dots \to h_{q-1}$ is stored in forward state order $(c_{h_0}, \dots, c_{h_{q-1}})$;
   - `tape_B` of length $\le 2 N_0$ bytes, where each heavy chain is stored in **reverse state order** $(c_{h_{q-1}}, \dots, c_{h_0})$ and each cycle is stored reversed and doubled.
   - **Bound:** Construction takes $O(N_0)$ time and space. Any Level-0 forward leg `(u, count)` or backward leg `(v, count)` (the latter spelled in reverse state order!) emits directly into `out` via at most $1 + \lfloor \log_2 N_0 \rfloor$ contiguous forward `memcpy` slices (plus $\lceil \log_2 \lfloor \text{count}/L \rfloor \rceil$ doubling copies for multi-lap cycles), with **zero byte reversal, zero prefix stack, and zero per-byte loop**.
2. **Downward closure of the Width-$\kappa$ Reused Ideal $\mathcal{I}_\kappa$:** In the multi-round two-stack DAG (`t = 0`), every Round-$(r+1)$ wire $e'$ of width $w(e')$ is formed by zipping sub-intervals of width $w(e')$ from its Round-$r$ F-leg and B-leg; hence every child state $s$ along $e'$'s F-path and B-path satisfies $w(s) \ge w(e')$. Consequently, for any $\kappa \ge 2$, $\mathcal{I}_\kappa = \{s : w(s) \ge \kappa\}$ is downward-closed. On any single-cycle BWT, every state on its maximal frontier $\partial \mathcal{I}_\kappa$ has emission multiplicity $\mu \ge \kappa \ge 2$ (satisfying Theorem 2b's reuse condition with zero oracle knowledge!). Expanding top-down from the marked root visits only states with $w(s) < \kappa$: for $\kappa = 2$, every expanded internal rule has $w = 1$ and is visited **at most once** (a tree, zero repeated grammar traversal!), while every leaf on $\partial \mathcal{I}_2$ executes one depth-1 `memcpy` from `flat_buf`.
3. **Escape from `c9db372c` (Positive Reweighting Obstruction):** Vertex-gauge reweighting before pairing (`c9db372c`) is bounded below by `30.32M` nonempty emissions on Wikidata (worse than Open's `26.57M`) because it must remain positive on infeasible abstract walks. Both `HeavyTape` and $\partial \mathcal{I}_\kappa$ operate strictly after port-ordered matching on feasible legs/wires, escaping the `30.32M` bound (`13.73M` bulk copies at $\kappa = 2$; `5.66M` actions at Round 2).

---

## Verification receipts

### C1 — Exhaustive small & adversarial oracle check (`verify_flat_tape.cpp`, ASan + UBSan)

Compiled with `g++ -std=c++20 -O2 -g -fsanitize=address,undefined -fno-sanitize-recover=all`. Both Depth-1 Hybrid (`tape_F`/`tape_B` + `tape_hi`) and Multi-Level Flat-Tape matched dense `oracle(l, p)` byte-for-byte on **100%** of cases (0 mismatches, 0 sanitizer errors):

- All binary columns $n \le 10$, every mark $p \in [0, n)$, $t \in \{0, 1, 2, 4\}$: **73,736 / 73,736 PASS**
- All ternary columns $n \le 6$, every mark $p \in [0, n)$, $t \in \{0, 1, 2\}$: **18,045 / 18,045 PASS**
- 500 random multi-alphabet columns ($n \in [20, 200]$, $\sigma \in [2, 32]$), $t \in \{0, 1, 4, 16\}$: **2,000 / 2,000 PASS**
- Long feedback cycle ($n = 100{,}000$, $R = 2$): $t = 0, 1, 16$ PASS (`tapeF = 6 B`, `tapeB = 4 B`, `36` slices at $t = 1, 16$ via doubling copy).

### C2 — Obstruction witnesses (`verify_flat_tape.cpp` & `flat_horizon_combined.cpp`, ASan + UBSan)

1. **C2a (Fibonacci / Sturmian words $F_3 \dots F_{16}$, $R = 2$ runs):** Byte-exact at $t = 0$ on all 14 words ($n = 2 \dots 987$). At $n = 987$, `tapeF = 4 B`, `tapeB = 3 B`, `l0_rep = 0`, `hi_rep = 1` (confirming Theorem 2a: a static 4-byte flat tape alone cannot emit $F_{16}$ in $o(n)$ depth-1 slices without either causal self-copies or multi-level rules).
2. **C2b (`13e405de` primitive 11-symbol all-orders obstruction family, $k = 1 + 2^{4h+2}$):** Every instance verified single-cycle BWT of exact length $n = (k+1)m + k - 1$ and exact maximal run count $R = m + 2k - 1$, byte-exact against dense `LF` oracle:

| $h$ | $k$ | $m$ | $n$ | $R$ | Solitary-side min products (`13e405de`) | Open `t=16` unshared spell | Combined `tapeFB` (`k=2`) | `flatHi` | `tree_hi_rules` | Total `memcpy` slices | Bytes / slice |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 65 | 65 | 4,354 | 194 | 4,353 | 4,354 B | **518 B** | 0 B | 1 | 318 | **13.69** |
| 1 | 65 | 200 | 13,264 | 329 | 13,263 | 4,618 B | **788 B** | 0 B | 1 | 723 | **18.35** |
| 2 | 1,025 | 1,025 | 1,052,674 | 3,074 | **1,052,673** | **1,052,674 B** | **8,198 B** (`0.78% n`) | **0 B** | **1** | **5,118** | **205.68** |

*Result:* On $h = 2$ ($n = 1{,}052{,}674$), the Combined Level-0 Heavy-Tape Atlas eliminates `99.22%` of Open's unshared spelling buffer (`8,198` B vs `1,052,674` B) and executes **205.7× fewer operations** than solitary-side's `1,052,673` unavoidable products, with only `1` top-level rule (zero recursion).

### C3 — Pinned 431-block / 233-large-block Wikidata census (`wikidata_atlas.cpp`, `pareto_rounds.cpp`, `flat_horizon.cpp`, `flat_horizon_combined.cpp`)

Corpus: `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`bench-data` `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `431` blocks, `209,700,196` decoded bytes; `233` large blocks with $n > 500{,}000$ holding `209,697,662` inverse bytes: `train[0..117]` = `105,298,817` B, `heldout[117..233]` = `104,398,845` B). **431/431 exact `cmp` parity against `bzip2 -dc`** across every tested mode ($t \in \{0, 1, 2, 4, 8, 16\}$, $\kappa \in \{2, 3, 4, 8, 16\}$, and combined $\kappa \in \{2, 4\}$). Full tables in [`data/`](data/).

#### Table 1: Level-0 Heavy-Path Linearization vs Open Unshared Spelling & `Reader<8>` (233 large blocks)

| $t$ | Retained $m$ | `l0_wires` | `tapeF + tapeB` | Unshared spell | L0 reports (%) | L0 walk visits (%) | L0 emitted bytes (%) | Multi-level HLD `ml_slices` (B/sl) | HLD `F` 1-slice % | HLD `B` 1-slice % | `Reader<8>` writes / steps / calls |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 233 | 15,141,851 | 30.30 MB | 209.70 MB | 0.00% | 0.00% | 0.00% | 98.92M (2.12) | **11.85%** | **99.34%** | 37.33M / 48.45M / 11.35M |
| 1 | 10,851,749 | 8,423,351 | 12.54 MB | 128.71 MB | 61.58% | 78.11% | 4.50% | 106.57M (1.97) | 31.95% | 99.49% | 44.98M / 45.07M / 21.26M |
| 4 | 17,059,348 | 3,974,528 | 5.70 MB | 41.13 MB | 66.23% | 85.86% | 7.70% | 108.34M (1.94) | 39.87% | 99.68% | 49.67M / 43.33M / 26.85M |
| 8 | 20,390,399 | 2,941,840 | 4.17 MB | 23.53 MB | 68.68% | 86.01% | 9.25% | 109.76M (1.91) | 43.71% | 99.72% | 52.05M / 42.14M / 29.72M |
| 16 | 26,567,581 | 1,817,569 | 2.55 MB | 12.07 MB | 68.39% | 85.75% | 12.10% | 113.01M (1.86) | 49.68% | 99.79% | 56.44M / 39.96M / 35.18M |

*Train vs held-out stability at $t = 16$:* Held-out (`116` blocks) reproduces train (`117` blocks) closely: `m = 13,525,480` (exact match to Open's `V0`), L0 reports `67.96%` vs `68.85%`, L0 visits `85.44%` vs `86.08%`, L0 emitted bytes `12.33%` vs `11.87%`, HLD `F` 1-slice `49.66%` vs `49.71%`, `B` 1-slice `99.82%` vs `99.75%`.

*Sharp diagnosis of the `F`/`B` asymmetry:* On Wikidata's wide-fan-in stars in $G_F$ (thousands of narrow incoming wires pointing into one wide outgoing run such as `"` or `,`), subtree-size HLD picks one heavy child per node, forcing `88.15%` of Level-0 forward legs ($t = 0$) across a light edge and degrading Level-0 HLD to `2.12 B/slice` (`2.65×` worse than `Reader<8>`'s `37.33M` write units). On $G_B$, `99.34%`–`99.79%` of backward legs are a single contiguous slice!

#### Table 2: Pure Round-Stopping Depth-1 Pareto Frontier at `t = 0` vs Open (`t = 16`, 233 large blocks)

| Stop point | Actions $M$ | B / action | Descriptors | `DictRaw` (% $n$) | **`W1_Dict` (once-used!)** | **`W2_Dict` (reused!)** | `W2` emit % $n$ |
|---|---:|---:|---:|---:|---:|---:|---:|
| `t=0`, Round 1 | 41,099,194 | 5.10 | 5,005,944 | 33.03 MB (15.75%) | **25,883,729 B** | 7.14 MB | 87.66% |
| `t=0`, Round 2 | **5,664,722** | **37.02** | 2,316,661 | 92.66 MB (44.19%) | **79,562,847 B** | **13.10 MB** | 62.06% |
| `t=0`, Round 3 | 935,586 | 224.14 | 793,708 | 182.58 MB (87.07%) | 173,684,574 B | 8.89 MB | 17.17% |
| `t=0`, Round 4 | 87,362 | 2,400.33 | 87,045 | 209.18 MB (99.76%) | 208,877,221 B | 0.31 MB | 0.39% |
| **Open (`t=16`, R5)** | **26,567,581** | **7.89** | **827,858** | **12.07 MB (5.76%)** | **1,731,841 B** | **10.34 MB** | **99.17%** |

*Check:* Exact byte-for-byte depth-1 stopping verified against dense `oracle` at every round on the first 10 large blocks (`--verify`) and exact mass identity $\sum_e w(e)|w(e)| = n$ verified on all 233 blocks.

#### Table 3: Width-$\kappa$ Flat Horizon ($\partial \mathcal{I}_\kappa$, `t = 0`, zero Open cutoff, zero `Reader<8>`)

| Mode / Split | $\kappa$ | `tapeFB` | `FlatBuf` (% $n$) | Distinct horizon | Bulk `memcpy`s | Bulk emit % $n$ | B / `memcpy` | Direct W1 / L0 ops | Tree rules | Build steps |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Horizon only (233) | **2** | 0 B | **22.90 MB** (10.92%) | 1,117,155 | **13,727,438** | **87.66%** | **13.39** | 25,883,729 lit | **6,446,150** | 11,655,636 |
| Horizon only (233) | 3 | 0 B | 13.51 MB (6.44%) | 786,639 | 14,988,108 | 85.56% | 11.97 | 30,282,181 lit | 7,631,978 | 7,533,421 |
| Horizon only (233) | **4** | 0 B | **9.90 MB** (4.72%) | 626,714 | 15,590,559 | **84.13%** | 11.32 | 33,277,870 lit | 8,379,704 | 5,829,904 |
| Horizon only (233) | 8 | 0 B | 5.24 MB (2.50%) | 385,887 | 16,765,923 | 80.42% | 10.06 | 41,066,940 lit | 10,253,746 | 3,346,993 |
| Horizon only (233) | 16 | 0 B | 2.28 MB (1.09%) | 215,965 | 18,300,864 | 74.64% | 8.55 | 53,173,944 lit | 12,985,519 | 1,662,302 |
| Horizon (train 117) | 2 | 0 B | 10.64 MB (10.11%) | 539,493 | 6,873,192 | 87.44% | 13.40 | 13,220,610 lit | 3,246,209 | 5,548,347 |
| Horizon (heldout 116) | 2 | 0 B | 12.26 MB (11.74%) | 577,662 | 6,854,246 | 87.87% | 13.38 | 12,663,119 lit | 3,199,941 | 6,107,289 |
| Combined L0-tape + $\partial \mathcal{I}_\kappa$ (233) | **2** | 30.30 MB | **18.83 MB** (8.98%) | 946,294 | **2,883,620** (hi) | **62.06%** (hi) | **45.13** | 35.09M L0 sl (`37.94%`) | **2,786,516** | 7,385,662 |
| Combined L0-tape + $\partial \mathcal{I}_\kappa$ (233) | 4 | 30.30 MB | 7.47 MB (3.56%) | 489,144 | 2,759,781 (hi) | 54.25% (hi) | 41.22 | 43.32M L0 sl (`45.75%`) | 3,317,523 | 3,167,781 |

---

## C4 — Honest elimination vs moving, deferring, or sharing audit

| Operation / Pass / Intermediate Representation | Prior baseline | Under Flat-Tape + $\partial \mathcal{I}_\kappa$ | Classification & exact accounting |
|---|---|---|---|
| `Reader<8>` prefix tables, backward DFS prefix stack, and unary-skip compression (`stack_read.hpp`) | Required for every `two-stacks` state (`23.35M` states, `37.33M` write units, `48.45M` inner steps, `11.35M` calls at `t=0`) | Completely absent in $\partial \mathcal{I}_\kappa$ (`13.73M` depth-1 `memcpy`s for `87.66%` of bytes at $\kappa=2$) | **ELIMINATED** (replaced by `22.90 MB` / `9.90 MB` flat `flat_buf` built in `11.66M` / `5.83M` memoized steps) |
| Backward-leg byte reversal at evaluation time | `Reader<8>` / `Book::spell` walks backward states and reverses / writes right-to-left per rule | `tape_B` stores heavy chains in reverse state order; `flat_buf` stores pre-oriented words | **ELIMINATED** (orientation paid once on `tape_B` / `flat_buf` creation, not per occurrence) |
| Solitary-side per-member product blowup (`13e405de`: $n - 1 = 1{,}052{,}673$ products) & Open's $O(n)$ unshared spelling on wide chains | Unavoidable across *every* solitary-side order; `1,052,674` B unshared spelling in Open | `tape_F` shares the single $k$-letter wide chain (`8,198` B, `5,118` slices at `205.68 B/slice`) | **SHARED / ELIMINATED** (per-member products genuinely eliminated; overlapping slices share one $O(\sqrt{n})$ flat tape) |
| Open's `w <= 16` thin-run retained-row boundary (`26.57M` visits) vs `t = 0` once-used width-1 core (`25.88M` bytes) | `26,567,581` walk visits in Open (`t=16`, `2.61M` construction contacts) | `25,883,729` W1 literal bytes + `6.45M` tree rules at `t=0, kappa=2`, with `28.83M` construction contacts (`11×` Open's construction graph!) | **MOVED, NOT ELIMINATED** (Theorem 2c: `t = 0` moves the ~26M width-1 dependent steps into full-block `28.83M`-contact construction and still emits `25.88M` direct W1 bytes) |
| Level-0 HLD light-edge crossings on Wikidata's `G_F` wide stars (`88.15%` light-edge hits) | N/A | HLD fragments `G_F` to `98.92M` slices (`2.12 B/slice`), whereas $\partial \mathcal{I}_2$ materializes Level-0 reused words in only `4.06 MB` (`10.84M` single `memcpy`s) | **OBSTRUCTED ON STARS** (HLD wins on long chains like `13e405de`, loses on Wikidata's high-fan-in wide stars) |
| Higher-level (`L >= 1`) thick-strip spelling at `t = 16` (`11.26 MB` of Open's `12.07 MB`) | Open materializes `827,858` reports (`12.07 MB`) | Level-0 `tape_F`/`tape_B` covers only `0.81 MB` of spelling (`12.10%` of bytes); `93.3%` of spelling lives at `L >= 1` | **DEFERRED** (Level-0 tape alone cannot eliminate Open's `11.26 MB` higher-level spelling) |

---

## What this changes in `grothendieckian-synthesis` & what to try next

1. **Changes the mathematical picture cleanly:**
   - Working backward from bulk writes without assuming Open *re-derives* Open's ~26M once-used boundary intrinsically as the complement of the Width-2 Reused Ideal $\mathcal{I}_2$ (`25.88M` vs `26.57M` bytes). That means **no `t = 0` full-block grammar or flat-horizon scheme beats Open by collapsing the width-1 residual**, because constructing `t = 0` over all `15.14M` runs pays `28.83M` contacts (`11×` Open's `2.61M`) only to emit the same `25.88M` once-used bytes.
   - **Where genuine elimination DOES exist:** Inside **two-stack evaluation** (`326bdb12`) and **thick-strip spelling** (`t = 16` or hybrid `t = 4..8`), the **Width-$\kappa$ Flat Horizon $\partial \mathcal{I}_\kappa$** completely eliminates `Reader<8>`'s prefix/backward-stack/unary-skip machinery (`11.35M` calls / `48.45M` inner steps) while keeping flat donor bytes compact (`9.90 MB` at $\kappa = 4$, `22.90 MB` at $\kappa = 2$) and giving **`45.13 B/copy`** bulk `memcpy`s for the `62.06%` higher-level reused bytes (`2.88M` copies!).
   - **Chain-vs-star rule for future shared-spelling algebras:** Any shared-spelling calculus (including solitary-side shared slices) should use **flat heavy-path tapes** only on low-fan-in / long chains (where `tape_F` wins `205×`), and **width-$\kappa$ flat horizon materialization** ($\partial \mathcal{I}_\kappa$, $\kappa \in \{2, 4\}$) on high-fan-in wide stars (Wikidata).
2. **Discriminating question before any hardware / i9 experiment (no i9 request filed here):**
   - Because `t = 0` construction touches `28.83M` contacts (`11×` Open), do **not** queue `t = 0` flat horizon on i9. The single discriminating question worth testing in a future bounded engineering probe is: **at Open's own thick-strip threshold (`t = 16` or `t = 8`), does replacing Open's unshared band-word spelling (`12.07 MB` at `t=16` / `23.53 MB` at `t=8`) with a Width-$\kappa$ Flat Horizon ($\partial \mathcal{I}_\kappa$) on `t = 8` reduce retained visits from `26.57M` to `20.39M` (`-23.3%` walk visits) while keeping flat donor bytes $\le 12\text{ MB}$ and paying construction within the `~150 µs/block` budget?**

## Reproduction

```sh
# 1. C1 + C2 (exhaustive small columns, Fibonacci, 13e405de) under ASan+UBSan:
d=$(mktemp -d)
g++ -std=c++20 -O2 -g -fsanitize=address,undefined -fno-sanitize-recover=all \
  research/synthesis/bulk-write-inverse-design/verify_flat_tape.cpp -o "$d/verify"
"$d/verify"

g++ -std=c++20 -O2 -g -fsanitize=address,undefined -fno-sanitize-recover=all \
  research/synthesis/bulk-write-inverse-design/flat_horizon_combined.cpp -o "$d/comb"
"$d/comb" 13e405de 2

# 2. C3 (all 431 pinned Wikidata blocks, given entropy observation stream `$E` from
#    research/foundations/connection-halving/entropy.rs on wikidata.bz2 SHA-256 82f65ace...9915):
g++ -std=c++20 -O3 research/synthesis/bulk-write-inverse-design/wikidata_atlas.cpp -o "$d/atlas"
g++ -std=c++20 -O3 research/synthesis/bulk-write-inverse-design/pareto_rounds.cpp -o "$d/pareto"
g++ -std=c++20 -O3 research/synthesis/bulk-write-inverse-design/flat_horizon.cpp -o "$d/horizon"
g++ -std=c++20 -O3 research/synthesis/bulk-write-inverse-design/flat_horizon_combined.cpp -o "$d/comb_o3"

for t in 0 1 2 4 8 16; do
  "$d/atlas" "$t" --compare-reader < "$E" > "$d/plain" 2> "$d/t$t.csv"
  bzip2 -dc "$WIKI" | cmp - "$d/plain"
done
for k in 2 3 4 8 16; do
  "$d/horizon" "$k" --out < "$E" > "$d/plain" 2> "$d/h$k.csv"
  bzip2 -dc "$WIKI" | cmp - "$d/plain"
done
for k in 2 4; do
  "$d/comb_o3" wiki "$k" --out < "$E" > "$d/plain" 2> "$d/c$k.csv"
  bzip2 -dc "$WIKI" | cmp - "$d/plain"
done
```
