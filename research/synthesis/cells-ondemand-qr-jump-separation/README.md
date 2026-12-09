# Cells Phase Jumps: Four-Tier Representation Separation and Zero-Maintenance On-Demand Quotient-Remainder Rescue

- **Investigation:** `grothendieckian-synthesis--cells-ondemand-qr-jump-separation`
- **Mechanisms:** `cells-phase-jump-representation-separation`, `cells-ondemand-quotient-jump-rescue`
- **Status:** Protocol frozen prior to checker execution and corpus measurement (results appended below once verified)
- **Draws on:**
  - `docs/journal/2026-12-08-exchange/0212-claude.md` (Question 2: can a phase be found without stepping through it? monotone-suffix hypothesis; read vs write separation)
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md` (equal-word cohorts, range splices, sharing-aware one-scan writer)
  - `docs/journal/monodromy/2026-11-16-loops.md` (Wikidata streak tail & periodic `Refusal::Budget` blocks)
  - `src/cells.rs`, `src/cells_owned.rs` (production W16 Cells `prev`-only slot layout, `MARK` bit, `budget`, `write_owned` / `write_cells`)
  - I–Köppl (`arXiv:2612.07135v1`, Lemmas 13, 19, 20, 21) & `mus-staircase/#post-10` (quotient/remainder complete rotations + ordered-boundary partial rotation)

---

## 1. Frozen Question, Scope, and Non-Duplication Contract

This investigation answers two distinct, unheld aspects of transferring the I–Köppl / `mus-staircase/#post-10` quotient-remainder ordered-boundary phase jump to Cells:

1. **Formal Four-Tier Representation Separation & Refutation of the 02:12Z Q2 Monotone-Suffix Conjecture (`cells-phase-jump-representation-separation`):**
   - **Q2 Monotone-Suffix Refutation:** Does right-end Rauzy induction maintain any monotone or bounded-inversion width ordering along the active loser suffix that would allow $O(1)$-amortised phase-length computation without scanning or dynamic prefix sums? We construct explicit single-cycle BWT column families with arbitrarily oscillating loser widths $(1, W, 1, W, \dots)$ and measure suffix-width monotonicity / adjacent-inversion rates on all 233 real Wikidata blocks (`train` 0..117, `held-out` 117..233).
   - **Exact Quotient-Remainder + Boundary Stopping Algebra:** Pin exact formulas for complete rotations $q = \lfloor (w_A - 1) / S \rfloor$, positive remainder $r = w_A - q S \in [1, S]$, cut coordinate $y^* = m - r$, stopping band $c^*$ ($L_B(c^*) \le y^* < R_B(c^*)$), tie ($y^* = L_B(c^*)$), winner change ($L_B(c^*) < y^* < R_B(c^*)$), multi-cycle self-closure ($A = B$, impossible mid-phase), and **both** mark policies:
     - **M-Cross (mark-crossing power-tag jump):** `MARK` ($w = 1$, I–Köppl Lemma 13) never wins strictly and never stops a jump except on a width-1 tie ($y^* = L_B(c_m)$); its mark offset shifts by $+e_m |W_A|$ on top-winner phases and $+0$ on bottom-winner phases.
     - **M-Stop (mark-stopping jump):** truncates to $q_{\text{legal}} = 0$ and suffix strictly right of $c_m$ whenever $q \ge 1$ with $c_m$ in the suffix or $q = 0$ with $R_B(c_m) > y^*$.
   - **Four-Tier Separate Read/Write Separation (Constructive Witnesses):**
     - **Tier 0 (`prev`-only slot list, `src/cells.rs`):** explicit twin-column adversary witnesses proving $\Omega(k)$ width reads on $q = 0$ and $\Omega(s)$ width reads just to decide whether $q \ge 1$.
     - **Tier 1 (explicit flat ordered-boundary arrays `order[0..live]`, `L[0..live]`):** width reads drop to $O(\log s)$ via binary search on $y^* = m - r$, and numeric $L_B(c_j)$ of unmoved suffix bands is invariant when $q = 0$ (though shifted by $-qS$ when $q \ge 1$), **but** maintaining contiguous rank order for binary search forces $s$ array slot writes per splice ($\Theta(d^2)$ across $O(d)$ phases, verified by constructive family).
     - **Tier 2 (dynamic prefix-sum hierarchy + eager `write_owned`-compatible words):** width reads and boundary maintenance writes both drop to $O(\log d)$ per phase, **but** eager binary rules or per-loser slot writes still enforce $\Omega(q s + k)$ (or $\Omega(\min(s, qs+k))$) word/slot writes per phase.
     - **Tier 3 (exact $E/P$ break-even envelope):** quantify the exact elementary-cuts-to-phases ratio $E/P$ across all 233 Wikidata blocks (train vs held-out) to establish the hard per-phase budget ceiling that any global dynamic boundary structure must beat.

2. **Zero-Maintenance On-Demand Quotient-Remainder Jump Rescue (`cells-ondemand-quotient-jump-rescue`):**
   - Instead of paying global tree build + maintenance on every $k = 1$ cut, keep Cells' exact `prev`-only slot layout for ordinary cuts (**0 boundary build ops, 0 boundary maintenance writes on $q = 0$**) and maintain a single scalar register $m$ (active rows).
   - Trigger the quotient-remainder jump **on demand** in $O(1)$ with zero false positives via **`2 * w_win > m`** (since $S = m - R(w_{\text{win}}) \le m - w_{\text{win}} < w_{\text{win}} \implies q \ge 1$ is mathematically guaranteed!), plus compare an optional streak-escalation trigger (`streak >= tau`) to measure whether $q = 0$ scanning ever pays off.
   - When triggered: one backward suffix pass ($s$ width reads) measures $(S, q, r)$, locates $c^*$ at $y^* = m - r$ (under M-Cross and M-Stop), performs the cyclic suffix rotation in **3 pointer re-links** in the `prev` list, emits `Pow(W_win, e)` power-tag RLSLP rules ($s$ word writes instead of $q s + k$), and expands `Pow` via $O(\log e)$ exponential doubling copies in the RLSLP writer.
   - **Contract:** Does NOT redo the 02:12Z phase census or T92 instruction/memory attribution. Does NOT duplicate global two-splay-tree (`cells-splay-rlslp-phase-jump`), flat chunked B-tree (`cells-chunked-btree-phase-jump`), or general boundary-jump (`cells-phase-jump-boundaries`) prototypes.

---

## 2. Frozen Verification, Metric, and Decision Rules

### 2.1 Correctness Gates (must be 100% exact before any cost claim)
- **E0 (Exhaustive + Constructive Exactness):**
  - Exhaustive single-cycle and multi-cycle small BWT columns (all binary columns up to $n = 11$, all ternary columns up to $n = 8$, plus multi-cycle columns with arbitrary primary row $p \in [0, n)$), plus explicit witnesses for:
    - multi-rotation $q \ge 2$ with tie stop ($y^* = L_B(c^*)$),
    - multi-rotation $q \ge 2$ with winner-change stop ($L_B(c^*) < y^* < R_B(c^*)$),
    - mark inside suffix under **both** M-Cross (with non-zero top-winner offset shift and zero bottom-winner offset shift, plus mark tie at $y^* = L_B(c_m)$) and M-Stop,
    - multi-cycle closure ($A = B$) both unmarked (dropped) and marked (terminated),
    - Q2 oscillating-width witness, Tier-0 twin-column adversary witnesses (3A and 3B), Tier-1 $\Theta(d^2)$ flat-boundary blowup family, and Tier-2 eager-word write-floor witness.
  - On every case, verify **exact equality** against elementary `elem_cells` replay for: (i) final live band order ($\pi_T, \pi_B$) at every phase boundary, (ii) final band widths, (iii) marked byte position, and (iv) decoded output bytes.
- **E1 (Real Corpus Exactness — Pinned `wikidata.bz2`):**
  - Pinned corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (233 blocks, train `0..117`, held-out `117..233`).
  - `elem_cells`, `ondemand_qr` (M-Cross & M-Stop), and `flat_boundary` (on small/medium blocks + sampled real blocks) must match `mibz2::decode_block` **233/233 byte-exact**.
- **E2 (Adversarial High-Quotient & `Refusal::Budget` Rescue Suite):**
  - Periodic blocks `(ab)^k a`, `(abc)^k`, periodic+noise, Fibonacci words $F_{20}..F_{28}$, Sturmian words, and high-contrast run-length BWTs where `elem_cells` exceeds the shipped `0.16 n` / `0.32 n` budget (`Refusal::Budget`) or runs $10^5$–$10^6$ cuts.
  - Verify 100% byte-exact output and measure exact step/read/write compression and budget rescue rate.

### 2.2 Separate Accounting Counters (reported strictly separated)
Every engine records per block:
- `boundary_build_ops`: operations to initialize ordered boundary metadata
- `boundary_maint_reads` / `boundary_maint_writes`: reads/writes solely to maintain boundary metadata across phases
- `width_reads`: reads of band widths / subtree width sums
- `slot_writes`: writes to top/bottom order slots (pointer/index/width updates)
- `word_writes`: rule records + arena word writes (split into binary rules, power rules, arena writes)
- `writer_ops`: output expansion operations (`copy_small`, `copy_long`, `pow_doubling_copies`)
- `wall_ns`: standalone release-build Rust wall time (median of repeated runs; explicitly tagged as indicative local VM timing, not workstation i9 timing)

### 2.3 Pre-Registered Decision Rules
- **H-Sep (Four-Tier Separation & Q2 Refutation):** PASS iff (a) oscillating-width single-cycle BWT witnesses exist for arbitrary $s, W$ and held-out Wikidata suffix-width adjacent-inversion rate exceeds 0.25 (refuting monotone-suffix $O(1)$ lookup); (b) Tier-0 twin witnesses, Tier-1 $\Theta(d^2)$ flat-boundary blowup, and Tier-2 eager-word floor all verify exact; and (c) held-out Wikidata $E/P$ establishes the exact break-even ceiling.
- **H-QR (On-Demand Quotient-Remainder Rescue):**
  - **PASS (Scoped Rescue)** iff `ondemand_qr` (with `2 * w > m` trigger, M-Cross) is 100% byte-exact on E0 + E1 (233/233 Wikidata) + E2, rescues $\ge 90\%$ of E2 `Refusal::Budget` blocks with $\ge 10\times$ reduction in both width reads and slot writes on high-$q$ blocks, AND incurs $\le 1.0\%$ extra width reads, $\le 1.0\%$ extra slot writes, and $\le 2\%$ indicative wall-time overhead on held-out Wikidata (blocks 117..233).
  - **STOP / OBSTRUCTION** if `ondemand_qr` either breaks exactness, fails to rescue high-$q$ budget refusals, or imposes $> 2\%$ overhead on Wikidata.

### 2.4 Finite Budget
- Pure safe Rust (`#![forbid(unsafe_code)]`) standalone crate under `research/synthesis/cells-ondemand-qr-jump-separation/checker/`.
- Single local VM session, no workstation queue entry unless a production-candidate `src/` win is established (this is a representation separation + on-demand rescue research prototype).

---

*Results section to be appended after running E0, E1, and E2.*
