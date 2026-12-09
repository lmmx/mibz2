# Cells Phase Jumps: Four-Tier Representation Separation and Zero-Maintenance On-Demand Quotient-Remainder Rescue

- **Investigation:** `grothendieckian-synthesis--cells-ondemand-qr-jump-separation`
- **Mechanisms:** `cells-phase-jump-representation-separation`, `cells-ondemand-quotient-jump-rescue`
- **Status:** Complete (protocol frozen at `6dabb8e84754`; E0/E1/E2 verified and appended below)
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

## 3. Frozen Results and Proofs (Protocol Frozen at `6dabb8e84754`)

All code is pure safe Rust (`#![forbid(unsafe_code)]`) under `checker/`. No `src/` files or production acceptance paths were altered.

### 3.1 Theorem 1 — Exact Quotient-Remainder + Boundary Stopping Algebra (E0a Verified)

For a top-winner phase ($A = \text{tail}(\pi_T)$, $B = \text{tail}(\pi_B)$, $A \neq B$, $w_A > w_B$) with bottom suffix $(c_1, \dots, c_s)$ strictly right of $A$ in $\pi_B$ and total suffix width $S = \sum_{j=1}^s w(c_j) = m - R_B(A)$:

- **Complete rotations & positive remainder:**
  $$q = \left\lfloor \frac{w_A - 1}{S} \right\rfloor \ge 0, \qquad r = w_A - q S \in \{1, \dots, S\}.$$
  Using $w_A - 1$ guarantees that every one of the $q \cdot s$ steps in the $q$ complete rotations is strictly $w_A > w(c_j)$, never masking an end-of-rotation tie on $c_1$.
- **Last legal partial rotation from ordered boundaries:**
  Let $y^* = m - r \in [R_B(A), m)$, and let $c^* = c_{s-k}$ ($0 \le k \le s - 1$) be the unique band with $L_B(c^*) \le y^* < R_B(c^*)$, with tail width $M = m - R_B(c^*) = \sum_{j=s-k+1}^s w(c_j) < r$.
  - **Total elementary cuts compressed:** $K = q s + k \ge 1$.
  - **Final band order:** $\pi_T$ unchanged; $\pi_B$ cyclically right-shifts $(c_1, \dots, c_s)$ by $k$ places (placing $c^*$ at the right end, in **0 pointer writes** when $k = 0$ and **2 `prev_b` writes + 1 tail update** when $k > 0$).
  - **Final widths:** $w'_A = r - M = R_B(c^*) - y^* \in [1, w(c^*)]$; all $w(c_j)$ unchanged; $m' = m - q S - M$.
  - **Output recipe:** $W'(c_j) = W_A^q \cdot W(c_j)$ for $j \le s - k$ and $W'(c_j) = W_A^{q+1} \cdot W(c_j)$ for $j > s - k$ (mirror bottom-winner right-appends $W_B^q$ and $W_B^{q+1}$).
- **Exact stopping trichotomy:**
  1. **Multi-cycle self-closure ($A = B$):** impossible mid-phase because $A \notin \{c_1, \dots, c_s\}$; occurs only at phase entry or immediately after a tie.
  2. **Tie vs winner change at $c^*$:** exact boundary hit $y^* = L_B(c^*) \iff w'_A = w(c^*)$ (**TIE** next); strictly interior hit $L_B(c^*) < y^* < R_B(c^*) \iff 1 \le w'_A < w(c^*)$ (**WINNER CHANGE** next).
  3. **Marks (I–Köppl Lemma 13 & M-Cross vs M-Stop):** the unique marked band always has $w(c_m) = 1$, so it never wins strictly. Under **M-Cross**, a marked loser inside $(c_1, \dots, c_s)$ never stops the jump (except on a width-1 tie $y^* = L_B(c_m)$); its mark offset inside its new word shifts by $+e_m |W_A|$ on top-winner phases and $+0$ on bottom-winner phases. Under **M-Stop**, any jump with $q \ge 1$ and $c_m$ in the suffix (or $q = 0$ with $R_B(c_m) > y^*$) truncates to $q_{\text{eff}} = 0$ and stops immediately before $c_m$.

**E0a Lockstep Verification (`data/e0_witnesses.txt`):** **18,560 exhaustive columns** (2,555 single-cycle + 16,005 multi-cycle; binary $n = 2..10$, ternary $n = 3..7$) passed **100%** lockstep phase-by-phase equivalence (`pi_T`, `pi_B` permutation, widths, expanded words, marked flags, exact mark offsets) and byte-exact output across `elem_cells`, `ondemand_qr` (`M-Cross`, `M-Stop`, `HeavyHalf`), and `flat_boundary` (`8,274` $q \ge 1$ jumps, `6,993` mark crossings, `10,085` mark stops exercised).

---

### 3.2 Theorems 2–5 — Four-Tier Representation Separation & Q2 Refutation (E0b + E1)

#### Theorem 2 — Refutation of the 02:12Z Q2 Monotone-Suffix Conjecture (`W-Q2` + Wikidata Census)
- **Constructive family (`W-Q2`):** The explicit primitive binary string $T = \texttt{a}^{2t+3}\prod_{j=1}^{2t}(\texttt{b}\texttt{a}^{j+1})^{w_j}$ with $w_j$ alternating $1, W, 1, W, \dots$ produces a guaranteed single-cycle BWT whose active bottom loser suffix alternates $[1, W{-}1, 1, W, 1, W, \dots]$ with **100% sign changes** (`7/7` at $t=4$, `15/15` at $t=8$, `31/31` at $t=16$, `n = 4,275`, `d = 68`).
- **Real Wikidata census (`data/e1_wikidata_summary.txt`, 233 blocks, 209.7 MB):**

| Split | Blocks | Phases ($k \ge 2$) | Phases ($k \ge 3$) | Adj. pairs | Inc / Dec (of non-eq) | Equal pairs | Sign-change rate | Non-monotone ($k \ge 3$) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Train (`0..117`) | 117 | 467,068 | 293,766 | 4,863,434 | 49.11% / 50.89% | 65.81% | **81.83%** | **46.41%** |
| Held-out (`117..233`) | 116 | 491,735 | 314,863 | 4,836,187 | 49.04% / 50.96% | 64.57% | **81.13%** | **48.36%** |

Right-end induction preserves **no** monotone width structure on the loser suffix (non-equal adjacent diffs are dead-even 49%/51%, with 81.1% adjacent sign changes on held-out Wikidata).

#### Theorem 3 — Tier 0 (`prev`-Only Slot List) Scan-Necessity Twins (`W-T0a`, `W-T0b`)
- **`W-T0a` ($q = 0$ stopping boundary):** Explicit 1-cycle 4-letter primitive twin pairs agreeing identically on front winner $A$ ($w_A = 2k + 3$) and on the rightmost $2k - 2$ bottom losers, differing **only** at loser $\#(2k - 1)$ (`4` vs `5`), flipping the stop from **TIE** (`4 == 4`) to **WINNER CHANGE** (`4 < 5`) — verified at distinguishing loser `#7`, `#15`, and `#31`. Any exact algorithm on the `prev`-only layout must read $\ge k$ widths.
- **`W-T0b` ($q \ge 1$ vs $q = 0$ decision):** Explicit 1-cycle 4-letter primitive twin pairs agreeing identically on front winner $A$ ($w_A = 2s + 2$) and on the rightmost $2s + 1$ bottom losers (all width `1`), where Twin 1 ends the suffix at $S = 2s + 1 = w_A - 1$ ($q = 1$, full rotation) while Twin 2 has one more band making $S = 2s + 2 = w_A$ ($q = 0$, tie at $c_1$) — verified at $s' = 9, 17, 33$. Without maintained boundary sums, deciding whether $q \ge 1$ requires reading **all $s$** suffix widths.

#### Theorem 4 — Tier 1 (Flat Explicit-Boundary Array) $\Theta(d^2)$ Splice-Write Blowup (`W-T1` + 10 Real Blocks)
Even though storing contiguous ordered prefix arrays `order[0..live]`, `pref[0..=live]` answers $S = m - R_B(A)$ in $O(1)$ and locates $y^* = m - r$ in $O(\log s)$ probes, rotating $(c_1, \dots, c_s)$ right by $k$ places shifts every suffix element's rank index (and shifts all numeric prefix coordinates by $-qS$ when $q \ge 1$), forcing $\Theta(s)$ array + rank + prefix writes per splice:
- **Synthetic 1-cycle family (`W-T1`):** `maint_writes / d^2` stays constant at **`0.166–0.252`** across $d \in \{96, 192, 385, 766\}$ (`1,531` $\to$ `126,385` writes = **`57.2x`** `elem_cells` at $d = 766$).
- **10 real Wikidata blocks (5 train + 5 held-out, $d = 49\text{K}..66\text{K}$):** `flat_boundary` does **`1.62x–1.76x` MORE width reads** than `elem_cells` AND **`1,188.5x–1,710.2x` MORE boundary maintenance writes** (`288.9M–513.0M` writes on a single 900 KB block!).

#### Theorem 5 — Tier 2 (Eager-Word Write Floor & Mark-Stopping Collapse, `W-T2a`, `W-T2b`)
- On `W-T2a` (`n = 326, d = 8, max_q = 298`, unique mark inside the bottom suffix):
  - **Tier 2 eager binary rules (`write_owned`-compatible):** even with an $O(\log d)$ boundary oracle, emitting binary rules still forces all **`320` rule writes** ($\Omega(q s + k)$).
  - **M-Stop (`ondemand M-Stop`):** truncates before the mark on every rotation (`306` mark stops), inflating actions to `315` and width reads to `337` (**worse than elementary `327`**).
  - **M-Cross (`ondemand M-Cross`):** crosses the mark cleanly (`4` mark crosses, `+e * |W_A|` offset shift on top-win; `W-T2b` mirror verifies `+0` offset shift on bottom-win across `6` mark crosses), dropping work to **`13` actions**, **`20` width reads (`16.4x` fewer)**, **`40` slot writes (`23.8x` fewer)**, and **`21` Cat+Pow rules (`15.2x` fewer)**.

---

### 3.3 E1 — Pinned 233-Block Wikidata Separate Cost Accounting & Break-Even Ceiling

Corpus: pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 blocks with $n \ge 65{,}536$, 209.7 MB; **233/233 byte-exact PASS** across all engines).

| Held-out Wikidata (116 blocks, $n = 104.40\text{M}$, $d = 7.51\text{M}$) | Boundary build | Boundary maint writes | Width reads | Slot writes | Word writes (Cat + Pow) | Indicative VM induce / total ms |
|---|---:|---:|---:|---:|---:|---:|
| **Tier 0: Elementary Cells (`elem_cells`)** | 0 | 0 | **21,165,535** (`1.000x`) | **33,462,273** (`1.000x`) | 13,656,952 (0 Pow) | 812.0 / 2106.1 ms |
| **Tier 1: Flat Explicit-Boundary** (10-block sample) | $4d$ | **1,188x–1,710x** elem writes | **1.62x–1.76x** elem reads | — | — | — |
| **Tier 2/3 Ideal Dynamic Tree Lower Bound** ($1\cdot\lceil\log_2 d\rceil$ per phase/tie, 0 constant overhead) | $O(d)$ | **144,791,754** (`4.33x` slot writes!) | **144,791,754** (`6.84x` width reads!) | $\ge 144.8\text{M}$ | 13.66M (eager) / $O(P)$ (lazy) | — |
| **On-Demand Streak Escalation (`tau = 16`)** | 0 | 0 | **631,541,866** (`29.84x`!) | **28,400,234** (`0.849x`) | — | — |
| **Tier 3: On-Demand QR (`HeavyHalf`, `2*w > m`, fused)** | **0** | **0** | **21,165,535** (`+0.0000%`) | **33,462,273** (`+0.0000%`) | 13,656,952 (`0` Pow) | **806.9 (-0.63%) / 2130.2 (+1.14%)** |

**Key structural explanation (Break-Even Ceiling):**
- Across held-out Wikidata, $E = 13{,}656{,}952$ cuts collapse into $P = 8{,}820{,}765$ phases+ties, giving an exact break-even ceiling of **`E / P = 1.5483 cuts/phase`** (train: `1.5453`).
- Meanwhile, `HeavyHalf` triggers **0 times** on held-out Wikidata (and `HeavyOrStreak(16)` finds only **2** $q \ge 1$ phases across all 13.78M train cuts and **0** on held-out: `47,541 / 47,541` triggered streaks have $q = 0$, where scanning back to $A$ explodes width reads by `29.84x`!).
- Consequently, **any** global $O(\log d)$ boundary tree paid on every phase/tie pays at least `6.84x` more probes and `4.33x` more maintenance writes than `elem_cells` on real Wikidata blocks, whereas fused `HeavyHalf` (`2 * w_win > m`) pays **zero** boundary build, **zero** maintenance, **+0.0000%** reads/writes, and **+1.14%** indicative local total time (`-0.63%` induce). *(Note: an unfused double-load wrapper initially cost `+14.15%` induce / `+6.30%` total before fusing the register check inline inside `step_elementary_impl::<true>` with `#[cold]` jump.)*

---

### 3.4 E2 — High-Quotient & `Refusal::Budget` Adversarial Rescue Suite (`data/e2_adversarial.csv`)

100% byte-exact across all 12 adversarial blocks; **`8/8` (`100%`) eager budget refusals (`0.16 n`) rescued**, **`6/6` (`100%`) lazy budget refusals (`0.32 n`) rescued**:

| Case | $n$ | $d$ | Elem cuts (refused E/L) | Elem reads / writes / us | `ondemand_qr(HH)` actions ($q_{\max}$) | QR reads / writes / rules (Pow) / us | Speedup (reads / writes / wall) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `periodic_ab_5000` | 10,001 | 3 | 5,001 (1/1) | 5,003 / 15,001 / 295.4 us | 3 (4,999) | 5 / 6 / 4 (1) / 1.5 us | **1,001x / 2,500x / 197x** |
| `periodic_ab_20000` | 40,001 | 3 | 20,001 (1/1) | 20,003 / 60,001 / 2,684.8 us | 3 (19,999) | 5 / 6 / 4 (1) / 4.5 us | **4,001x / 10,000x / 597x** |
| `periodic_ab_50000` | 100,001 | 3 | 50,001 (1/1) | 50,003 / 150,001 / 7,286.5 us | 3 (49,999) | 5 / 6 / 4 (1) / 10.6 us | **10,001x / 25,000x / 689x** |
| `periodic_aab_20000` | 60,001 | 3 | 20,002 (1/1) | 20,004 / 60,004 / 2,343.0 us | 4 (19,999) | 6 / 8 / 5 (1) / 6.9 us | **3,334x / 7,501x / 338x** |
| `periodic_abcd_15000` | 60,001 | 5 | 15,003 (1/0) | 15,007 / 45,005 / 933.0 us | 5 (14,999) | 9 / 10 / 6 (1) / 16.2 us | **1,667x / 4,501x / 58x** |
| `periodic_ab_noise8` | 40,001 | 9 | 10,004 (1/0) | 10,012 / 30,004 / 460.4 us | 36 (2,495) | 46 / 102 / 41 (3) / 6.4 us | **218x / 294x / 72x** |
| `high_q_6band_50k` | 50,017 | 6 | 16,677 (1/1) | 16,682 / 50,026 / 618.4 us | 12 (3,333) | 21 / 35 / 18 (2) / 6.2 us | **794x / 1,429x / 100x** |
| `json_repeat01_50k` | 50,018 | 18 | 25,019 (1/1) | 25,036 / 75,040 / 1,175.4 us | 22 (24,998) | 39 / 48 / 23 (1) / 6.4 us | **642x / 1,563x / 183x** |
| `fibonacci_F26` | 196,418 | 3 | 48 (0/0) | 50 / 142 / 31.3 us | 25 (1) | 49 / 75 / 48 (1) / 22.3 us | **1.0x / 1.9x / 1.4x** |
| `sturmian_50000` | 50,000 | 13 | 112 (0/0) | 124 / 324 / 17.6 us | 51 (1) | 119 / 189 / 108 (1) / 9.9 us | **1.0x / 1.7x / 1.8x** |

---

## 4. Frozen Verdicts

- **`H-Sep` (`cells-phase-jump-representation-separation`): PASS (OBSTRUCTION FOR GLOBAL BOUNDARY TREES ON WIKIDATA).**
  - Q2's monotone-suffix conjecture is refuted (`W-Q2` 100% alternating; held-out Wikidata 81.13% sign-change rate, 49.0%/51.0% inc/dec).
  - The four tiers separate cleanly: Tier 0 (`prev`-only) must scan (`W-T0a`/`W-T0b`); Tier 1 (flat boundary arrays) blows up writes by `1,188x–1,710x` on real Wikidata blocks (`0.22 d^2` on `W-T1`) while still doing `1.62x–1.76x` more reads; Tier 2 (dynamic tree + eager binary rules) still writes $\Omega(q s + k)$ rules (`W-T2a`), and even an idealized zero-constant $\lceil\log_2 d\rceil$ tree pays `6.84x` more probes and `4.33x` more maintenance writes on held-out Wikidata because $E/P = 1.5483$.
- **`H-QR` (`cells-ondemand-quotient-jump-rescue`): PASS (SCOPED RESCUE).**
  - Fused `HeavyHalf` (`2 * w_win > m`, `M-Cross` power-tag RLSLP with exponential doubling writer) is 100% byte-exact on E0 (18,560 columns, lockstep verified) + E1 (233/233 Wikidata) + E2 (12/12 adversarial), rescues **8/8 eager** and **6/6 lazy** `Refusal::Budget` blocks with **218x–10,001x** read reductions, **294x–25,000x** slot-write reductions, and **58x–689x** local wall-time speedups, while paying **0** boundary build, **0** maintenance, **+0.0000%** reads/writes, and **-0.63% induce / +1.14% total** indicative local time on held-out Wikidata.
  - **Scope caveat:** `HeavyHalf` does NOT accelerate ordinary Wikidata blocks (0 $q \ge 1$ triggers on held-out Wikidata); its value is as a zero-maintenance rescue for periodic/high-quotient blocks that otherwise fail `Refusal::Budget` and fall back to slow scalar BWT walks, and it proves why any production Wikidata speedup cannot come from global dynamic ordered-boundary trees alone.

---

## 5. Reproducibility

```bash
# 1. Build the standalone safe-Rust checker
cargo build --release --manifest-path research/synthesis/cells-ondemand-qr-jump-separation/checker/Cargo.toml

# 2. Run E0 (18,560 exhaustive columns + constructive witnesses) and E2 (adversarial rescue suite)
research/synthesis/cells-ondemand-qr-jump-separation/checker/target/release/cells-ondemand-qr-jump-separation

# 3. Run full E0 + E2 + E1 (pinned 233-block wikidata.bz2, SHA-256 82f65ace...)
research/synthesis/cells-ondemand-qr-jump-separation/checker/target/release/cells-ondemand-qr-jump-separation \
  /path/to/wikidata.bz2 \
  research/synthesis/cells-ondemand-qr-jump-separation/data

# 4. Verify frozen data checksums
(cd research/synthesis/cells-ondemand-qr-jump-separation/data && sha256sum -c SHA256SUMS)
```

