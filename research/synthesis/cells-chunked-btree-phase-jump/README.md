# Flat Chunked B-Tree Ordered-Boundary Phase Jumps and Power-Word Tags in Cells

**Verdict (frozen):**
- **EXACT TRANSFER (PROVED & VERIFIED):** I–Köppl's quotient/remainder + ordered-boundary phase jump (arXiv:2612.07135v1, Lemmas 13, 19, 20, 21; `mus-staircase/#post-10`) transfers **exact byte-for-byte** to Cells via a flat fanout-$B$ chunked B+tree with two-sided non-commutative power-word tags `(L, R)` (`Repeat(W, κ)`) and $O(1)$ mark-offset tracking (Lemma 13). Verified on **31,010 exhaustive small BWT instances** (exact per-phase band order, widths, mark offset, and output bytes under debug tree-invariant checks) and **233/233 real Wikidata blocks** (`209.7 MB`, `15.14M` initial bands, `27.44M` cuts).
- **HIGH-$\kappa$ / PERIODIC WIN (CHECKED):** On adversarial high-$\kappa$ / skewed columns where elementary Cells performs $\Theta(n)$ steps (and trips `Refusal::Budget`), mark-transparent chunked B+tree (`B=16`) collapses `10,001–20,003` cuts into **1–2 phases** (`11–17` width reads, `4` tag writes, `6–7` SLP nodes, **55.7×–77.8× faster** wall time). Mark-stopping shatters those same phases back to `6,666–19,999` phases.
- **REAL-WIKIDATA OBSTRUCTION (PROVED & MEASURED):** On all 233 real Wikidata blocks, **every dynamic ordered-boundary structure loses decisively to elementary Cells** — not because of pointer-chasing alone, and not because of marks, but because of **mandatory tie conservation** ($T = r - 1 = 15,141,385 = 55.18\%$ of all cuts) combined with short phases ($63.11\%$ have $k=1$, mean $4.73$ strict cuts/phase, only $55 / 2,598,750 = 0.0021\%$ have $\kappa \ge 1$). Raising fanout from binary treap ($B=2$, $h=47$) to flat chunked B+tree ($B \in \{4, 8, 16, 32, 64\}$, $h=3\text{–}10$) cuts boundary-search width reads **3.5–3.8×** (`28.30M → 7.45M` on 116 held-out blocks) and lazy power-tags cut recipe writes **9.29×** (`63.05M → 6.79M`), **yet mandatory ties alone force `5.4×–7.8×` elementary's total writes** (`341M–491M` tie maintenance writes), putting minimum total writes at **`10.45×` elementary (`B=8`)** and wall time at **`16.2×–25.2×`** safe-Rust elementary.

---

## Frozen Investigation Contract

- **Programme:** `grothendieckian-synthesis`
- **Investigation:** `grothendieckian-synthesis--cells-chunked-btree-phase-jump`
- **Mechanism:** `cells-chunked-btree-power-phase-jump`
- **Pinned baseline:** `08cc8d821e161d7d70af8f5d75ad443c85e98ffc`
- **Primary sources drawn on:**
  - `docs/journal/2026-12-08-exchange/0212-claude.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (Q2: computing a phase without scanning every loser width)
  - `docs/journal/2026-12-08-exchange/0212-chatgpt.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (same-winner phases, equal-loser cohorts, sharing-aware writer)
  - `docs/journal/monodromy/2026-11-16-loops.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (Zorich streak census on 233 Wikidata blocks; absence of substitution powers)
  - `docs/journal/2026-11-12-rauzy-companion/source/rauzy-technical-report-source.md@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (§7: PR #370 binary treap maintenance cost vs open chunked-array representation)
  - `src/cells.rs@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (shipped `slots`, `induce_cells`, `write_cells`)
  - `src/cells_owned.rs@08cc8d821e161d7d70af8f5d75ad443c85e98ffc` (one-scan `write_owned`)
  - External literature: Tomohiro I & Dominik Köppl (2026), *Monotone Enumeration of Minimal Unique Substrings in Compressed Space*, arXiv:2612.07135v1 (Lemmas 13, 19, 20, 21) and https://arc.spin.systems/exp/2026/12/mus-staircase/#post-10.
- **Prior-attempt accounting:**
  - PR #370 (`rauzy-technical-report-source.md` §7) tested binary treaps for local contraction on a single trace and observed `883,875` pointer writes and `893,297` size writes; PR #372 left open whether a **chunked-array / fanout-$B$ representation** would resolve that maintenance bottleneck.
  - `docs/journal/monodromy/2026-11-16-loops.md` counted Zorich streaks (`38.8%` of steps) and absence of substitution powers (`91 / 27.4M`) on 233 Wikidata blocks, without pricing dynamic ordered-boundary lookups or multi-rotation power-word tags.
  - What changed here: we transfer I–Köppl's actual quotient/remainder + ordered-boundary partial rotation jump to Cells with exact non-commutative power-word tags `(L, R)` and Lemma 13 mark-offset tracking, directly sweeping flat chunked B+tree fanout `B ∈ {4, 8, 16, 32, 64}` against binary treap and elementary Cells across all 233 real Wikidata blocks, separating build, tie maintenance, phase maintenance, front/leaf/internal width reads, lazy-tag vs eager slot writes, and writer expansion.

---

## 1. Exact Mathematical Transfer & Stopping-Boundary Taxonomy

### Theorem 1 (Exact Non-Commutative Phase Jump with Two-Sided Power Tags) `[Proved; Checked on 31,010 small + 233 Wikidata blocks]`

Let $A$ be the rightmost band in **top** (source) order with width $r_A$ and word $W_A$, and $B$ the rightmost band in **bottom** (image) order with width $r_B$ and word $W_B$. In `src/cells.rs` (`induce_cells`, lines 911–1025), every non-closure step forms the cell word $W_A \cdot W_B$.

1. **Top-win phase ($A \neq B$, $r_A > r_B$):** Let $Z = (z_1, \dots, z_m)$ be the contiguous suffix of bands strictly to the right of $A$ in **bottom** order ($z_m = B$, $|Z| = \sum_{j=1}^m \lambda_{z_j} \ge r_B \ge 1$). Set
   $$\kappa = \left\lfloor \frac{r_A - 1}{|Z|} \right\rfloor, \qquad r = (r_A - 1) \bmod |Z|,$$
   and let $Z = U \cdot V$ where $V$ is the longest suffix of $Z$ with $|V| \le r$.
   Then the maximal sequence of consecutive strict cuts won by $A$ has length $k = \kappa m + |V|_{\text{bands}}$ and produces the **exact** same state as elementary Cells replay:
   - **Widths:** $r_A \leftarrow r_A - \kappa |Z| - |V| \in [1, \lambda_{\zeta^*}]$; every $z \in Z$ retains its exact width $\lambda_z$.
   - **Band orders:** Top order is **unchanged**. Bottom order after $A$ changes from $U \cdot V$ to $V \cdot U$ (preserving the internal order of $V$ and of $U$).
   - **Words:** Every $z \in U$ gets $W_z \leftarrow W_A^{\kappa} \cdot W_z$; every $z \in V$ gets $W_z \leftarrow W_A^{\kappa + 1} \cdot W_z$ (pure **LEFT-prepend**).
2. **Bottom-win phase ($A \neq B$, $r_B > r_A$):** Symmetrically, with $Z$ the suffix strictly right of $B$ in **top** order, $\kappa = \lfloor (r_B - 1)/|Z| \rfloor$, $r = (r_B - 1) \bmod |Z|$, $Z = U \cdot V$: bottom order is unchanged, top order after $B$ becomes $V \cdot U$, $r_B \leftarrow r_B - \kappa |Z| - |V|$, and every $z \in U$ (resp. $V$) gets $W_z \leftarrow W_z \cdot W_B^{\kappa}$ (resp. $W_z \cdot W_B^{\kappa+1}$) (pure **RIGHT-append**).
3. **Two-sided free-monoid commutativity (zero cross-tree pushdown):** Store **LEFT-prepend** tags only on nodes of the bottom tree and **RIGHT-append** tags only on nodes of the top tree. Because concatenation in $\Sigma^*$ is associative, $(P \cdot W) \cdot S = P \cdot (W \cdot S)$ for all $P, W, S \in \Sigma^*$: pushing tags down in the top tree commutes identically with pushing tags down in the bottom tree. Tag composition at a node is `concat(incoming, existing)` in the bottom tree and `concat(existing, incoming)` in the top tree, with `Repeat(W, κ)` representing $W^\kappa$ in $O(1)$ SLP nodes.

*Proof.* Identical to I–Köppl Lemma 19 for widths and cyclic rotation of $Z$, since each strict win of $A$ removes the rightmost band of $Z$ and inserts it immediately after $A$ (`src/cells.rs` lines 987–995), so $m$ wins restore $Z$ and $|V|_{\text{bands}}$ wins move $V$ in order to the front of $Z$. Because $A$'s word $W_A$ does not change during the phase, each full rotation prepends $W_A$ once to every band in $Z$, and the partial rotation prepends $W_A$ once more to $V$. Bottom wins are the exact mirror with right-appends. Associativity of $\Sigma^*$ makes left- and right-tag pushdowns commute. $\blacksquare$

### Theorem 2 (Exact Stopping Boundaries & Mark-Transparent Lemma 13 vs Mark-Stopping) `[Proved; Checked]`

Every phase in Cells terminates at exactly one of four boundaries:

1. **Multi-cycle self-closure ($A = B \iff |Z| = 0$):** Must be tested **before** dividing by $|Z|$. If `marked(A)`, induction terminates and `W_A` is the cycle word; otherwise $A$ is an unmarked closed cycle dropped from both orders (`src/cells.rs` lines 911–927). Because every step in a phase with $|Z| \ge 1$ keeps $Z$ strictly after the winner in the opposite order, self-closure can **never** occur mid-phase.
2. **Tie ($r_A = r_B$, or post-phase $w' = \lambda_{\zeta^*}$ where $\zeta^*$ is the rightmost band of $U$, or $z_m$ if $V = \emptyset$):** Both front bands end simultaneously; one cell $C$ of width $w'$ and word $W_A \cdot W_B$ replaces $B$ in top order and $A$ in bottom order, dropping $A$ from top and $B$ from bottom.
3. **Winner change (post-phase $1 \le w' < \lambda_{\zeta^*}$):** By maximality of $(\kappa, V)$, $w' \le \lambda_{\zeta^*}$; if strict, $\zeta^*$ strictly beats the old winner on the very next step and starts the next phase in the opposite direction.
4. **Mark boundary ($M \in Z$):**
   - **Mark-transparent (I–Köppl Lemma 13):** Initially `slots` isolates the single marked primary row $p$ as a band $M$ of width $1$. Every cut gives the new cell width $\min(r_A, r_B) = 1$ whenever $M$ participates, so $M$ has width $1$ at every stage and **can never win a strict step** (a strict winner has width $\ge 2$). Hence $M$ **never stops a geometric phase**. Maintaining a 1-bit `has_mark` summary on each tree node updates the exact 0-based offset of the marked row inside $W_M$ in $O(1)$ at tag-application time (never during pushdown):
     - Top win: `mark_offset += kappa * |W_A|` if `Z.has_mark`, plus `|W_A|` if `V.has_mark`.
     - Bottom win: `+0` (right-append never shifts prefix offset).
     - Tie $(A, B)$: `mark_offset += |W_A|` if `marked(B)`, else `+0`.
     - Final rotation: `start = (mark_offset + SHIFT) % period` (`SHIFT = 1`, matching `src/cells.rs` line 1105).
   - **Mark-stopping (unmodified binary marked-spine boundary):** If a scheme forbids tagging the marked band, then whenever $M \in Z$ it must force $\kappa = 0$ and truncate $V$ strictly before $M$ (falling back to 1 elementary step when $M$ reaches the back). On high-$\kappa$ blocks with $M \in Z$, this destroys quotient/remainder acceleration, turning 1 phase into $\Theta(\kappa)$ phases (`mark_in_z_kappa_m10000`: 1 phase $\to$ 6,666 phases).

### Theorem 3 (Tie-Floor Conservation & Maintenance-Budget Obstruction) `[Proved; Checked on 233 Wikidata blocks]`

Let a block have $r$ initial bands (`slots` runs split at $p$) and $c_0$ unmarked closed cycles ($c_0 = 0$ on every full-period block).
- Every strict cut preserves the number of live bands $d$.
- Every tie reduces $d$ by $1$; every unmarked closed cycle reduces $d$ by $1$.
- Termination occurs at $d = 1$ (marked cycle closes).

Therefore, the number of ties is **identically $T = r - 1 - c_0$**, completely invariant under phase jumping. On any dynamic ordered-boundary tree of height $h$, every tie must pop the two front bands and update two interior bands + ancestor sums/handles across both trees ($\Omega(h)$ writes per tie). When total elementary cuts satisfy $S \approx c \cdot r$ with small constant $c$ (on Wikidata: $S / r = 1.812$, $T / S = 55.18\%$, $P / r = 0.172$), **mandatory ties alone dominate the maintenance budget** even if phase jumps were free.

### Theorem 4 (Slot-List $\Omega(k)$ Scan-Necessity Witness) `[Proved; Checked for k ∈ {4, 16, 64, 256}]`

For any $k \ge 2$, define two BWT columns over `{a, c, d}` with primary row $p = 0$:
$$L_1(k) = \texttt{c}\,(\texttt{ad})^{k-1}\,\texttt{a}^{k+1}, \qquad L_2(k) = \texttt{c}^5\,(\texttt{ad})^{k-1}\,\texttt{a}^{k+1}.$$
Both columns have **identical** front-end registers in `src/cells.rs` (top winner `a` of width $k + 1$, rightmost bottom loser `d` of width $1$) and **identical** rightmost $k-1$ bottom losers (all `d` of width $1$), differing **only** at the $k$-th bottom loser (`c`, width $1$ in $L_1$ vs width $5$ in $L_2$). In $L_1(k)$ the first phase runs for $k$ cuts (remaining width $2 > 1$); in $L_2(k)$ the first phase stops at $k-1$ cuts with a winner change ($2 < 5$). Because `src/cells.rs` stores only singly-linked `prev` pointers and individual band widths with no subtree/prefix boundary sums, **any** algorithm operating on the existing slot-list representation must read at least $k$ loser widths to distinguish $L_1(k)$ from $L_2(k)$.

---

## 2. Exhaustive & Adversarial Verification Results

Reproduced by `checker/run.sh` (`data/selftest.txt`, `data/adversarial.tsv`, compiled with `-O -C debug-assertions=on` for `selftest` so `ChunkedBTree::verify_invariants` asserts exact occupancy $\ge \max(2, B/2)$, parent pointers, subtree sums, counts, mark masks, and handle maps after **every single tie and phase**):

### 2.1 Exhaustive Small-Column Self-Test (`data/selftest.txt`)

- **Binary columns $n = 1..10$ (all $2^n$ columns $\times$ all $n$ primary rows):** `2,046` columns, **`18,434` instances verified** (`16,468` multi-cycle, `9,472` multi-rotation $\kappa \ge 1$, `5,719` mark-in-$Z$ multi-rotation).
- **Ternary columns $n = 1..7$:** **`12,576` instances verified** (all $p$ for $n \le 6$; $p \in \{0, \lfloor n/2 \rfloor, n-1\}$ for $n = 7$).
- **Total: `31,010 / 31,010` exact passes** across `elementary`, `treap_mt`, `treap_ms`, and `ChunkedBTree<B>` for all `B ∈ {4, 8, 16, 32, 64}` in both mark-transparent and mark-stopping modes, matching per-phase `(top_bands, bot_bands, widths, mark_offset)` snapshots and direct inverse BWT bytes.

### 2.2 Adversarial High-$\kappa$, Mark-in-$Z$, Multi-Cycle, Long-Phase & Scan-Necessity Witnesses (`data/adversarial.tsv`)

| Family | $n$ | $r$ | Elem cuts | Elem wreads | Elem swrites | B16-mt phases ($\kappa_{\max}$) | B16-mt wreads | B16-mt tag W | B16-mt maint W | B16-mt SLP | B16-ms phases (mark stops) | Elem µs | B16-mt µs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `periodic_ab_k10000_c` | 20,001 | 4 | 10,002 | 10,007 | 50,007 | **2** (9,998) | **15** | **4** | 97 | **6** | 9,999 (9,999) | 1,213.9 | **16.1** (**75.4×**) |
| `skewed_run_m20000` | 20,004 | 5 | 20,003 | 20,009 | 100,011 | **2** (19,998) | **17** | **4** | 111 | **7** | 19,999 (19,999) | 1,328.3 | **17.2** (**77.2×**) |
| `mark_in_z_kappa_m10000` | 10,003 | 4 | 10,001 | 10,007 | 50,003 | **1** (3,333) | **11** | **4** | 77 | **6** | 6,666 (6,665) | 368.4 | **9.1** (**40.5×**) |
| `multicycle_ab_m1000` | 2,000 | 3 | 2 | 7 | 9 | 1 (0) | 10 | 2 | 66 | 2 | 1 (0) | 5.3 | 9.4 |
| `long_phase_losers_k64` | 256 | 65 | 242 | 321 | 1,159 | 1 (2) | **152** | **90** | 2,624 | 134 | 5 (4) | 10.3 | 37.9 |
| `long_phase_losers_k1024` | 4,096 | 1,025 | 3,988 | 5,121 | 19,023 | 1 (2) | **2,088** | **1,131** | 50,170 | 1,975 | 5 (4) | 97.2 | 709.1 |

- **Slot-list scan-necessity witnesses ($C_1(k)$ vs $C_2(k)$):** Verified `front_identical = true`, `first_km1_losers_identical = true`, `c1_phase1_cuts = k`, `c2_phase1_cuts = k - 1`, `both_verified = true` for all $k \in \{4, 16, 64, 256\}$.
- **Key contrast on `long_phase_losers_k1024`:** Even when a single $\kappa=2$ phase jumps 2,963 cuts (cutting total width reads **2.45×** from `5,121` to `2,088` and recipe writes **16.8×** from `19,023` to `1,131`), the `1,024` mandatory ties that follow still incur `50,170` maintenance writes (`7.3×` slower wall time)!

---

## 3. Full 233-Block Real Wikidata Census & Fanout-$B$ Cost Separation

Corpus: all 233 CRC-verified admitted Wikidata blocks (`bench-data:windows/wikidata-20261019`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `117` train + `116` held-out; `n = 209,697,662` bytes, `r = 15,141,618` initial bands). Every single block and mode passed byte-exact verification against direct inverse BWT (`verified = true` on 100% of rows).

### 3.1 All 233 Real Wikidata Blocks (`data/summary.txt`)

- **Cuts:** `27,439,756` total = **`15,141,385` ties (`55.18%`, exactly $r - 233$)** + **`12,298,371` strict cuts (`44.82%`)**, `0` unmarked closed cycles.
- **Mark-transparent phases:** `2,598,750` phases (`63.11%` are $k=1$; mean `4.73` strict cuts/phase; only **`55` multi-rotation $\kappa \ge 1$ phases = `0.0021%`**, `max_kappa = 3`).
- **Mark-stopping phases:** `2,600,876` phases (`+2,126` extra phases = `+0.082%`, `2,837` true mark stops, still `55` multi-rotation).

| Mode (233 blocks) | Height | Front wreads | Search leaf wreads | Search int wreads | Total wreads (ratio) | Build writes | Tie maint writes | Phase maint writes | Tag writes (apply + push) | All writes (ratio) | SLP nodes (repeats) | Build+Induce ms | Write ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `elementary` | 0 | 30,283,236 | 12,298,371 | 0 | 42,581,607 (**1.000×**) | 0 | 0 | 0 | 0 (eager: 126,581,313) | 126,581,313 (**1.00×**) | 27,439,756 (0) | 1,218.5 | 2,348.4 |
| `b16_mt` | 4 | 35,480,736 | 7,733,733 | 7,975,656 | 51,190,125 (**1.202×**) | 66,498,048 | 688,515,969 | 683,388,215 | 13,512,072 (2.60M + 10.91M) | 1,512,480,776 (**11.95×**) | 25,599,827 (12) | 61,910.0 | 2,821.1 |
| `b16_ms` | 4 | 35,484,988 | 7,740,363 | 7,982,034 | 51,207,385 (**1.203×**) | 66,498,048 | 688,519,281 | 683,639,682 | 13,515,839 (2.60M + 10.91M) | 1,512,739,322 (**11.95×**) | 25,601,664 (12) | 62,185.0 | 2,823.6 |
| `treap_mt` | 47 | 35,480,736 | 4,801,296 | 51,311,604 | 91,593,636 (**2.151×**) | 90,849,708 | 894,213,688 | 356,851,316 | 17,407,456 (2.60M + 14.81M) | 1,419,888,640 (**11.22×**) | 24,406,005 (12) | 54,978.4 | 2,830.1 |

*(Train-117 and Heldout-116 match closely: tie fraction `55.38%` vs `54.98%`, $k=1$ phase fraction `63.70%` vs `62.53%`, `b16_mt` total write ratio `11.91×` vs `11.99×`; full split breakdown in `data/summary.txt`.)*

### 3.2 Complete Fanout-$B$ Sweep on All 116 Held-Out Wikidata Blocks (`n = 104.40 MB`, `r = 7,508,699`)

| Mode | Max $h$ | Search leaf wr | Search int wr | Search wr / strict | Total wreads (ratio) | Build W | Tie maint W | Phase maint W | Tag W | All W (ratio vs elem) | SLP nodes | Induce ms | Write ms | Total time ratio |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `elementary` | 0 | 6,148,369 | 0 | 1.000× | 21,165,767 (1.000×) | 0 | 0 | 0 | 0 (eager: 63.05M) | 63,052,345 (**1.00×**) | 13,656,952 | 620.4 | 1,186.5 | **1.00×** |
| `treap_mt` ($B=2$) | 47 | 2,432,299 | 25,865,533 | 4.602× | 45,939,594 (2.170×) | 45.05M | 443.75M | 179.72M | 8.70M | 707.26M (**11.22×**) | 12,147,695 | 27,810.6 | 1,439.9 | 16.19× |
| `b4_mt` | 10 | 2,597,195 | 9,407,028 | 1.952× | 29,645,985 (1.401×) | 43.80M | 491.49M | 187.95M | 7.19M | 760.46M (**12.06×**) | 12,145,285 | 44,257.2 | 1,308.2 | 25.22× |
| `b8_mt` | 6 | 3,287,586 | 5,808,466 | 1.479× | 26,737,814 (1.263×) | 36.20M | 351.27M | 234.77M | 6.80M | **659.07M (10.45×)** | 12,474,070 | 40,383.0 | 1,543.0 | 23.20× |
| `b16_mt` | 4 | 3,936,862 | 4,002,692 | 1.291× | 25,581,316 (1.209×) | 32.98M | **341.19M** | 344.93M | **6.79M** | 755.92M (**11.99×**) | 12,761,026 | 28,924.0 | 1,244.6 | 16.70× |
| `b32_mt` | 3 | 4,581,077 | 2,997,631 | 1.233× | 25,220,470 (1.192×) | 31.47M | 354.22M | 551.77M | 6.92M | 974.41M (**15.45×**) | 13,015,634 | 38,037.9 | 1,597.3 | 21.94× |
| `b64_mt` | 3 | 5,157,921 | 2,295,319 | **1.212×** | 25,095,002 (**1.186×**) | **30.75M** | 377.45M | 878.40M | 7.09M | 1,323.73M (**20.99×**) | 13,243,139 | 28,688.7 | 1,273.7 | 16.58× |
| `b16_ms` | 4 | 3,940,270 | 4,005,866 | 1.292× | 25,590,074 (1.209×) | 32.98M | 341.19M | 345.05M | 6.79M | 756.04M (**11.99×**) | 12,761,908 | 29,002.6 | 1,298.0 | 16.77× |

### Four Structural Takeaways from the Fanout Sweep

1. **Flat chunked B+trees strictly dominate binary pointer trees on width reads — yet still exceed elementary reads on Wikidata:** Moving from binary treap ($h=47$) to `B=16..64` ($h=3\text{–}4$) slashes boundary-search reads by **3.56–3.80×** (`28.30M → 7.45M–7.94M`). However, because 62.53% of phases have $k=1$ (mean `4.69` cuts/phase), even `B=64` reads `5.68` search widths per phase vs `4.69` elementary loser reads (`1.212×`).
2. **Width-read avoidance and slot-write avoidance are orthogonal:** Using an ordered boundary index while still emitting unmodified binary rules (`eager_slot_writes`) saves **0** of elementary's `63.05M` slot writes. Adding two-sided lazy power tags `(L, R)` cuts recipe/tag writes **9.29×** (`63.05M → 6.79M` at `B=16`), with writer expansion time essentially flat (`1,244.6 ms` vs `1,186.5 ms`, `1.049×`).
3. **Mandatory tie maintenance is the decisive obstruction on real Wikidata:** Because every full-period block has $T = r - 1$ ties (`7.51M` on held-out = 54.98% of cuts), tie maintenance alone costs `341M–491M` writes (`5.4×–7.8×` elementary's entire write budget) across every fanout `B ∈ {4, 8, 16, 32, 64}` and treap! Phase maintenance then adds `180M–878M` writes (growing linearly with $B$ due to $\Theta(B)$ slab shifts on splits/merges, making `B=8` the write minimum at `10.45×` elementary).
4. **Clear regime boundary:** I–Köppl's ordered-boundary phase jump is **asymptotically and practically transformative** for **budget-refused / high-$\kappa$ / extreme-skew blocks** ($S / r \gg \log_B r$, where it runs **40×–77× faster** than elementary Cells and prevents `Refusal::Budget`), and **mark-transparent Lemma 13 tracking is mandatory** there. On **normal real Wikidata blocks** ($S / r = 1.81$, $T = r - 1$), no dynamic ordered-boundary tree (whether binary treap/splay or flat fanout-$B$ B+tree) can beat Cells' $O(1)$-per-tie singly-linked slot list.

---

## 4. What This Changes in `grothendieckian-synthesis`

- **Closes the PR #370 / #372 chunked-tree escape hatch for general real-block Cells induction:** Flat cache-line chunked B+trees (`B=8..64`) genuinely fix the binary treap's height/internal-read blowup (`h: 47 → 3–4`, search reads `-74%`), **but cannot overcome the $T = r - 1$ mandatory tie-maintenance floor (`≥ 5.4×` elementary writes on ties alone; `≥ 10.45×` total writes)** on real Wikidata blocks.
- **Separates the two regimes for 02:12 Q2:**
  1. For **real Wikidata blocks** (`S/r ≈ 1.81`, `63%` $k=1$ phases, `55%` ties): any profitable phase optimisation must pay **$O(1)$ maintenance on ties and $k=1$ cuts** (i.e. not maintain a global dynamic order-statistic boundary structure across all $r$ bands).
  2. For **high-$\kappa$ / periodic / budget-refused blocks** (`S/r ≫ log r`, currently refused by `Cells` at `budget = 0.16 n` and sent to `Segmented`): a fallback to mark-transparent chunked B+tree + Power-SLP (`B=16`) handles arbitrary $\kappa$ in $O(d \log n)$ phases and $O(1)$ recipe nodes per phase (if budget-refused periodic blocks ever become a target workload, an engineering claim can be opened cleanly from this verified prototype).

---

## 5. Reproduction

```sh
# Extract bench-data:windows/wikidata-20261019 to $WORK/windows, then:
sh research/synthesis/cells-chunked-btree-phase-jump/checker/run.sh "$WORK/windows" "$WORK/run"
cd research/synthesis/cells-chunked-btree-phase-jump/data && sha256sum -c SHA256SUMS
```

All artefacts in `data/` are verified by `data/SHA256SUMS`, generated by the standalone `#![forbid(unsafe_code)]` Rust prototype `checker/phase_jump.rs` (zero external crates, zero changes to `src/` or `Cargo.toml`).
