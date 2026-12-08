# Frozen Protocol: Context-Readable Equivariant Clocks & Numeric Rank-Chart Induction

- **Investigation:** `permutation-product-discovery--context-clock-numeric-induction`
- **Mechanisms:** `context-clock-exact-transport`, `numeric-rank-chart-induction`
- **Status at freeze:** Pre-data (frozen prior to inspecting any train or held-out block of `wikidata.bz2`)
- **Primary sources:**
  - `docs/journal/2026-12-05-algebra-of-computational-structures/standardisation-and-first-return-induction-synthesis.md` (§6–§7.2, §7.3)
  - `docs/journal/2026-12-05-algebra-of-computational-structures/first-return-induction-synthesis-reviews.md` (Claude & Dot reviews)
  - `docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis.md` (§8, §10, §12.1, §12.3)
  - `docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis-reviews.md` (Dot & Claude reviews)
  - `frontier/atlas/products/2026-12-02-affine-repeat-absorption.md`
  - `research/composition-probes/open-selective-contraction/RESULTS.md` (frozen Wikidata Open split)

## 1. Research Question

Do fixed-width context-readable equivariant clocks (ISO-8601 timestamps, entity/property IDs, fixed-width GUID/hex fields, and interior numeric contexts) or numeric rank-chart inductions ($k \in \{2, 3, 4\}$, $q \in \{1, 2, 4, 8\}$, distinguishing leading vs preceded-by-digit interior contexts) yield compact exact endpoint-and-emission jumps that replace enough **non-repeat current `OpenCells` (`L = 16`) edge work** on held-out Wikidata blocks to repay phase, membership, exit, Open-word-split, and coordinate-adaptation costs?

## 2. Frozen Corpus, Split, and Baseline Contract

- **Primary corpus:** `wikidata.bz2` built via `bench/wikidata.py` from `origin/bench-data` (`bench/wikidata.json`), exact SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` total blocks, `233` full Open-admitted blocks matching `rec_len * 64 >= n && rec_len * 100 < n * 21 && n <= 900_000` and production `OpenCells` admission).
- **Frozen train / held-out split** (identical to `research/composition-probes/open-selective-contraction/RESULTS.md`):
  - **Train:** admitted Open blocks `0..117` (`117` blocks) — used for sanity verification and structural inspection of edge cases.
  - **Held-out:** admitted Open blocks `117..233` (`116` blocks, `104,398,845` B) — evaluated ONCE with the frozen probe binary; no model parameter or threshold may be altered after inspecting held-out output.
- **Exact baseline (`OpenCells`, `L = 16`):**
  - On each block's exact BWT column $L[0..n)$ and primary index `orig_ptr`, define the production `OpenCells` retained row set $R_{\mathrm{Open}} \subseteq [0, n)$ exactly as in `src/open.rs`: maximal $L$-runs of width $\le 16$ are retained, thick runs ($> 16$) are eliminated, and if `orig_ptr` lies inside a thick run `[pos, pos + w)` it splits into `[pos, orig_ptr)` (kept iff $\le 16$), `{orig_ptr}` (kept), and `[orig_ptr + 1, pos + w)` (kept iff $\le 16$).
  - Every retained row $r \in R_{\mathrm{Open}}$ on the marked cycle corresponds to exactly one outgoing baseline Open edge (in both `FL` forward and `LF` reverse directions). Total baseline Open edge work is $E_{\mathrm{Open}} = |R_{\mathrm{Open}}|$ (for primitive single-cycle blocks; exact cycle visit count on arbitrary columns).
  - **Baseline Open-edge credit rule (§12.1):** An excursion covering $e \ge 0$ retained Open rows replaces at most $\max(0, e - 1)$ Open edges if the jump itself executes as one dispatch step (and $0$ edges if $e \le 1$). Furthermore, if an excursion's entry or exit falls **strictly inside** an existing Open edge's thick-strip multi-byte word (not on an $R_{\mathrm{Open}}$ row), it splits an existing Open word and incurs a paid **Open-word split** (locator + splice penalty, counted explicitly and charged at $\ge 1$ edge equivalent).
- **Mandatory repeat-exclusion filter (§12, reviews):**
  - Exclude credit for any byte position (and any Open edge starting at such a position) covered by:
    1. **Short-period repeats:** any maximal periodic run $T[a..b)$ with period $p \in [1, 64]$ and length $b - a \ge \max(2p, 8)$.
    2. **Affine-repeat-absorbable Open edges:** any baseline Open edge whose emitted word $W_{\mathrm{Open}}$ is a nontrivial power $U^k$ ($k \ge 2$, $|U| \le 16$) or single-byte repetition of length $\ge 2$.
  - Report both raw and repeat-excluded figures so the exclusion is auditable.

## 3. Experiment 1 — Context-Readable Equivariant Clocks with Exact Transport & Emission (§12.1)

### 3.1 Frozen Catalogue of Field Grammars (`F1`–`F6`)
Each grammar assigns exact byte positions in the decoded block $T[0..n)$ (equivalently BWT rows $i$ via $s_i = \mathrm{SA}[i]$) to a field occurrence with exact phase $\phi \in \{0, \dots, h-1\}$ (offset from field start; `FL` increments $\phi \mapsto \phi + 1$):

1. **`F1` (`iso_ts_full`, fixed width $h = 21$):** Exact match of `[+-][0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z`.
2. **`F2` (`iso_ts_tail`, fixed width $h = 10$):** Exact match of `T[0-9]{2}:[0-9]{2}:[0-9]{2}Z` (sub-field clock for time-of-day portion).
3. **`F3` (`entity_id_qp`, bounded width $h \in [3, 12]$):** Exact match of `[QP][1-9][0-9]{1,10}` delimited on both sides by non-alphanumeric bytes (`!(b.is_ascii_alphanumeric() || b == b'_')`), with phase $\phi = 0$ at `Q`/`P` and $\phi = 1..d$ at each digit (and separately tracked remaining-length reverse phase $\phi_{\mathrm{rev}} = d - \phi$).
4. **`F4` (`interior_digit_run`, variable width $m \ge 4$):** Maximal ASCII digit runs `[0-9]{m}` ($m \ge 4$, delimited by non-digits), decomposed into leading phase ($\phi = 0$, preceded by non-digit) vs interior phases ($\phi \ge 1$, preceded by digit — Claude's Benford correction).
5. **`F5` (`guid_hex_36`, fixed width $h = 36$):** Exact match of RFC-4122 hex GUID `[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}` (e.g. Wikidata claim IDs).
6. **`F6` (`decimal_frac`, variable width):** Maximal signed/unsigned decimal fractions `[0-9]+\.[0-9]{2,}` (delimited by non-digits), with phase $\phi$ relative to the decimal point `.` ($\phi = 0$ at `.`, negative before, positive after).

### 3.2 Strict Separation of Measured Quantities (Dot's Separation & §12.1)
For every grammar `F1`–`F6` and bounded context widths $K \in \{2, 3, 4, 6, 8\}$ (both forward-only $F_K(i) = T[s_i..s_i+K)$ and 1-left-plus-forward $(L[i], F_K(i))$):

1. **Phase-readable coverage (clock only — zero executable credit):**
   - A context signature $u$ is **phase-certifying** iff every row $i \in [0, n)$ with context $u$ belongs to grammar $F$ at the **exact same phase** $\phi(u)$ (zero false positives, zero cross-phase collisions).
   - Record: fraction of all $n$ bytes, fraction of $R_{\mathrm{Open}}$ retained rows (raw and repeat-excluded), number of distinct certifying context intervals $M_{\mathrm{int}}(K)$ in BWT row order (the membership/phase interval-table size), and number of dependent `FL` reads needed if evaluated from $L$ without an interval table.
2. **Oracle-clock induced return map & executable transport/emission test:**
   - Even granting the **exact oracle phase clock** $\phi$ for free, induce the `FL` first-return map across each field occurrence from its entry ($\phi = 0$, or first certified phase $\phi_{\mathrm{cert}}$) to exit ($\phi = h-1$ or field end):
     - **Open edges inside excursions:** exact count of baseline $R_{\mathrm{Open}}$ rows strictly traversed inside field occurrences, net replaceable Open edges $\Delta E_{\mathrm{Open}} = \sum_{\text{occ}} \max(0, e_{\mathrm{occ}} - 1)$ (both raw and repeat-excluded), and exact count of **interior Open-word splits** where entry or exit lands strictly inside an Open thick-strip word.
     - **Model M1 (Constant-word affine strip jumps, width $\ge 2$):** On the induced entry-to-exit map over entry rows, partition by maximal contiguous slope-$+1$ runs with identical emitted excursion word $W$. Measure how many Open edges are replaced by multi-row bands (width $\ge 2$) vs singleton bands (width $1$, which are row-sized lookup records and receive zero compression credit!).
     - **Model M2 (Parameterised arithmetic coordinate-to-word generator):** Test whether the entry row coordinate $i$ (raw BWT row $i \in [0, n)$ AND compacted Open rank $r \in [0, m)$) satisfies a piecewise-affine chart with $\le 64$ pieces per block that determines BOTH the emitted variable bytes AND the exit coordinate $\mathrm{dst}(i)$.
     - **Model M3 (Induced-map compressibility bound):** Report exact distinct emitted excursion words $\sigma_{\mathrm{ex}}$, maximal equal-word/slope-$+1$ runs $r_{\mathrm{ex}}$, and the **compression ratio** $r_{\mathrm{ex}} / \Delta E_{\mathrm{Open}}$ (records required per Open edge replaced).
3. **Exits and coordinate adaptation:**
   - Measure exact early-exit rate (excursions departing the fixed-width grammar before target phase $h-1$, or variable-length exits for `F3`/`F4`/`F6`), plus the exact discontinuity count when mapping raw BWT row intervals $I(u) \subseteq [0, n)$ into compacted `OpenCells` retained coordinates $r \in [0, m)$.

## 4. Experiment 2 — Numeric Rank-Chart & Real First-Return Induction (§7.2)

For fixed digit lengths $k \in \{2, 3, 4\}$ ($10^k \in \{100, 1000, 10000\}$) and fixed multiplicities $q \in \{1, 2, 4, 8\}$ (plus per-block optimal median $q^*$ as a diagnostic control):

1. **Four frozen domains:**
   - `D_all`: all rows $i \in [0, n)$ with $k$-byte forward context $C_k(i) \in [0-9]^k$.
   - `D_interior`: rows in `D_all` with $L[i] \in [0-9]$ (preceded by a digit — Claude's Benford fix).
   - `D_leading`: rows in `D_all` with $L[i] \notin [0-9]$ (Benford control).
   - `D_open`: `D_all` $\cap R_{\mathrm{Open}}$ (and `D_interior` $\cap R_{\mathrm{Open}}$) in compacted Open rank coordinates $r \in [0, m)$.
2. **Chart fit ($i = b + q v + \ell$, $0 \le \ell < q$):**
   - Measure: present values count ($|\{v : \mu(v) > 0\}| / 10^k$), missing values, multiplicity distribution ($\min, \mathrm{med}, \max$, CV, fraction with $\mu(v) = q$), exact intervening non-numeric rows inside the bounding row span $[\min I, \max I)$, and total chart exception rate $\epsilon_{\mathrm{chart}}$ (fraction of span rows violating $i = b + qv + \ell$ under best offset $b$).
   - **Frozen chart budget:** $\epsilon_{\mathrm{chart}} \le 0.05$ AND value coverage $\ge 0.90$.
3. **FL context-shift and modulo-10 affine feedback catalogue:**
   - Under `FL`, each $i \in U_k$ shifts $v \mapsto (10v + c) \bmod 10^k$ iff next byte $c \in [0-9]$, else **exits** $U_k$.
   - Record one-step continuation rate vs exit rate.
   - For continuing rows, test the frozen affine mod-10 feedback catalogue $c \equiv (\alpha_\ell \cdot v + \beta_\ell) \bmod 10$ across all $100$ pairs $(\alpha, \beta) \in (\mathbb{Z}/10)^2$ per lane $\ell \in [0, q)$ (and for $k = 2$, also general linear-in-digits $a_0 d_0 + a_1 d_1 + \beta \bmod 10$, $1000$ triples), reporting exact digit-prediction accuracy and exact successor-coordinate accuracy.
4. **Actual exact first-return induction (§7.2):**
   - On EVERY block (even if the rank chart fails, so the induction geometry is measured directly), compute the **exact first-return map** of `FL` to $S = ([0, n) \setminus U_k) \cup B_k$ for two frozen subsections inside $U_k$:
     - `B_00`: $\{i \in U_k : C_k(i) \text{ starts with } \text{"00"}\}$ (literal §7.2 subsection);
     - `B_end0`: $\{i \in U_k : C_k(i) \text{ ends with } \text{"0"}\}$ (higher-frequency 10% subsection control).
   - Verify 100% byte-exactness of every induced map against `mibz2::bwt::walk` on synthetic blocks and every Wikidata block.
   - Measure: exit-before-hitting-$B$ rate, mean excursion length in bytes and in **replaced Open retained edges** (raw and repeat-excluded), piece growth (induced maximal slope-$+1$ equal-word runs and distinct return words vs replaced Open edges), and interior Open-word splits.

## 5. Frozen Stage Gates & Rejection Criteria (Pre-Data)

1. **Stage 0 (Exactness & Positive Synthetic Witness — mandatory PASS before real data):**
   - Exhaustive finite checks + synthetic positive witnesses (including a constructed BWT block with exact zero-exception fixed-width clock & numeric rank-chart + affine mod-10 counter where `OpenCells` keeps thin runs and our probe MUST recover $\epsilon_{\mathrm{chart}} = 0$, $100\%$ affine feedback accuracy, $100\%$ phase certification, and positive net Open edge replacement), plus periodic and multi-cycle column checks.
   - `100%` byte-exactness of every induced first-return map against `mibz2::bwt::walk`.
2. **Stage 1 (Train Sanity & Audit — `wikidata[0..117]`):**
   - Verify `117/117` byte-exact induction and Open-edge accounting; inspect structural breakdown.
3. **Stage 2 (Held-Out Decision — `wikidata[117..233]`, `116` blocks, `104,398,845` B):**
   - **Context-Clock Rejection Rule (§12.1):** Reject the **fixed-format context-clock kernel** if across every frozen grammar `F1`–`F6`, repeat-excluded net Open retained edges replaceable by compact non-singleton jump-and-emitter rules (after subtracting interior Open-word splits and entry/exit visits) is **$< 5.0\%$** of baseline $E_{\mathrm{Open}}$, OR if required rule+exception records per replaced Open edge exceeds **`0.50`**.
   - **Numeric Rank-Chart & Induction Rejection Rule (§7.2):** Reject the **complete-context numeric rank-chart and affine transducer** if across all $(k, q) \in \{2, 3, 4\} \times \{1, 2, 4, 8\}$ and both `D_all` and `D_interior`:
     - mean chart exception rate $\epsilon_{\mathrm{chart}} > 0.05$ or value coverage $< 0.90$; OR
     - affine mod-10 feedback exactness $< 0.95$; OR
     - under actual first-return induction to `B_00`, exit-before-return rate $> 0.50$ or repeat-excluded net Open retained edges replaced $< 2.0\%$ of $E_{\mathrm{Open}}$.
4. **Stage 3 (Conditional Prebuilt Consumer Timing — §12.3 / §7.3):**
   - Run ONLY if at least one frozen family clears Stage 2. If so, build a standalone `#![forbid(unsafe_code)]` prebuilt consumer with full membership, phase, emission, exit, and coordinate-adaptation costs, and time it interleaved (`n = 7`, pinned CPU 0, warm + 64 MiB cold, baseline + native) against matched `OpenCells`.
   - If NO family clears Stage 2, **do not build a paid constructor**; publish the exact quantitative obstruction with synthetic positive witness, raw TSV artifacts, SHA-256 manifest, product receipt, and delta.

## 6. Budget & Hygiene

- Time budget: $\le 90$ minutes total (matching lease window).
- Standalone probe crate under `research/permutation-product-probes/context-clock-numeric-induction/` with `#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release`.
- Zero edits to `src/`, root `Cargo.toml`, `bench/`, or `frontier/atlas/catalog.json`.
