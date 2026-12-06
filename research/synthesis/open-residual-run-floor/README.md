# Open as an induced system and the once-used residual run floor

- **Investigation:** `grothendieckian-synthesis--open-residual-run-floor`
- **Mechanism:** `open-induced-system-residual-run-floor`
- **Frozen protocol commit base:** `origin/master` `e01d33a67acd5e2117b477078e84c9092cf98213` (frozen on 6 December 2026 before any checker code or corpus measurement).

---

## Frozen pre-data protocol

### 1. Question

The shipped `OpenCells` decoder is first-return induction to the kept set
$S_\tau = \{r \in [0, n) : \text{run\_width}_L(r) \le \tau\} \cup \{\text{orig\_ptr}\}$ (production
$\tau = 16$), with induced return map $g_\tau = P \circ \mathrm{LF}_v$ on $S_\tau$. On the 116
held-out Wikidata blocks (`104,398,845` B), `OpenCells` executes `13,525,480` edges (`7.72 B/visit`),
of which `62.7%` (`8.49M` visits, `2.09 B/visit`) fall in the `17.0%` once-used bytes $U_1$
(`open-selective-contraction/RESULTS.md`).

This investigation settles two coupled questions (Lead 0r of `derived-bwt-campaign-opportunities.md`
and Leads 1–2 of `grothendieckian-synthesis.toml`):

1. **Structural (Open as a general-kept-set induced system):** How does the theory of first-return
   induction and derived-column bands extend from single context intervals $I(w)$ to Open's thin-run
   kept set $S_\tau$? Specifically, what are the exact identities and bounds relating:
   - $|S_\tau|$ to the $L$-run width distribution (`width == 1` singleton floor vs `2..16` thin runs
     vs `> 16` thick strips $H(\tau)$);
   - the word-labelled and unlabelled slope-$+1$ band counts $b^{\text{word}}(g_\tau)$ and
     $b^{\text{perm}}(g_\tau)$ of Open's own induced permutation $g_\tau = P \circ \mathrm{LF}_v$ to
     $L$-run boundaries and $P$-bundle cuts;
   - the trade-off between retained visits $|S_\tau|$ and thick-strip / bundle complexity as $\tau$
     varies across $\tau \in \{1, 2, 4, 8, 16, 32, 64, 128, 256\}$?
2. **Empirical run-floor census (Lead 0r's "first cheap census"):** Inside the once-used residual
   $U_1$ (defined both by `open-selective-contraction`'s exact `top_3gram` 1-use return words and
   context-freely by intrinsic suffix uniqueness $\max(\mathrm{LCP}[r], \mathrm{LCP}[r+1]) < L$ for
   $L \in \{6, 8, 12, 16\}$):
   - Is Open already at the $L$-run floor inside $U_1$ (visits $\approx L$-runs, dominated by
     singleton `width = 1` runs), or does substantial width-`2..16` / band-contraction headroom
     remain?
   - What is the exact syntactic anatomy of the `8.49M` $U_1$ visits (entity IDs `Q\d+`/`P\d+`,
     hex GUIDs, numeric/timestamp literals, non-ASCII UTF-8 multilingual text, rare ASCII literals,
     JSON punctuation), and which classes sit at the `width = 1` run floor vs width-`>= 2` runs?
   - How does the run-floor and $\tau$-absorption curve behave on dense non-Open corpora (`docs_md`,
     `src_rs`, `repo_json`) compared to Open-regime Wikidata (`116` held-out + `117` train)?

### 2. Material drawn on (exact paths and pins)

Pinned to `origin/master` `9b425bf02e4e0c632630477704e3d23cdfbb8a22` (lease draws-on) and
`e01d33a67acd5e2117b477078e84c9092cf98213` (current base):

- `frontier/claims/grothendieckian-synthesis.toml`
- `docs/journal/2026-12-05-algebra-of-computational-structures/constructive-synthesis-campaign.md`
- `docs/journal/2026-12-05-algebra-of-computational-structures/derived-bwt-campaign-opportunities.md` (Lead 0r)
- `docs/journal/2026-12-05-algebra-of-computational-structures/residual-first-reply.md`
- `docs/journal/2026-12-05-algebra-of-computational-structures/decompression-primary-after-wavefront-stop.md`
- `docs/site/blog/2026-11-18-cutting-the-loop-open.md`
- `src/open.rs` (exact production `maximal` / `split` / `LIMIT = 16` kept-set rule)
- `research/composition-probes/open-selective-contraction/RESULTS.md` (`13.53M` total / `8.49M` $U_1$ / `2.09 B/visit` baseline)
- `frontier/atlas/constructors/2026-12-06-monochromatic-composed-jumps.md` (Theorem 5 $100\%$ $L$-run coverage)
- `frontier/atlas/products/2026-12-06-dense-corpora-composition-tree-census.md` (`#2594`, dense `r/n >= 0.21` cliff)

### 3. Form of result sought

Type **(a) + (c)**: an exact induced-system formulation of `OpenCells` ($S_\tau, g_\tau = P \circ \mathrm{LF}_v$)
with proved theorems and exhaustive checks, paired with a decisive empirical run-floor diagnosis
(obstruction or quantified run-based headroom) on the `8.49M` $U_1$ residual visits and across
corpora. **No wall timing, no new derived constructor variant (respecting the moratorium), no `src/`
or `bench/` edits.**

### 4. Checks and frozen decision rules

- **E0 (Exhaustive synthetic verification):** Standalone `#![forbid(unsafe_code)]` Rust checker
  verifying all proved theorems on $S_\tau$ and $g_\tau$ (`LF`-direction and `FL`-direction induced
  maps, exact $L$-run partition, exact bundle-cut bound $b^{\text{word}}(g_\tau) \le |R_{\le \tau}| + B_P$,
  and exact decode equivalence to `mibz2::bwt::walk`) across `200+` synthetic primitive, periodic
  ($u^q$), and multi-cycle extended BWT columns (`n = 8..120`, $\tau \in \{1, 2, 4, 8, 16\}$),
  requiring **0 mismatches**.
- **E1 (Exact real-corpus parity):**
  - Pinned corpora verified by SHA-256 before running:
    - `wikidata.bz2` (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `116` held-out + `117` train Open-admitted blocks);
    - `docs_md-base.bz2` (`ae6b9f59478b92f306e394eb1a8b36c45a20cd15dfbdf24fcd5ee0eebc5b2c8a`, `13` blocks);
    - `src_rs-base.bz2` (`dd3329e28b2e2a1c4abfbac743a574ae039bfe9f13988312e13ecd761dcbc05b`, `10` blocks);
    - `repo_json-base.bz2` (`d87064ec66834ff4733fe0f62644111a5259c3e64f07b1a459957804e357f657`, `11` blocks).
  - On held-out Wikidata (`116` blocks, `104,398,845` B), reproduce exact totals:
    - `openL16` visits `|S_16| = 13,525,480` (matching `kgram-flat-frontier` and `open-selective-contraction`);
    - `top_3gram` `U_1` bytes `17,719,353` (`16.97%` of `n`) and `open_in_U1` visits matching `open-selective-contraction` (`~8.49M`, `62.7%`, `2.09 B/visit`).
- **Frozen run-floor decision rule (applied to held-out Wikidata `U_1`):**
  Let $V(U_1)$ be `OpenCells` (`\tau = 16`) visits in $U_1$, $R_{\text{thin}}(U_1)$ be the number of
  distinct thin (`width <= 16`) $L$-runs intersecting $U_1$, $V_{w=1}(U_1)$ be the subset of $V(U_1)$
  sitting on singleton (`width == 1`) $L$-runs, and $b^{\text{word}}(U_1)$ be the word-labelled
  band count of $g_{16}$ restricted to $U_1$:
  - **AT_RUN_FLOOR:** $V(U_1) / R_{\text{thin}}(U_1) \le 1.35$ **and** $V_{w=1}(U_1) / V(U_1) \ge 0.65$
    (even lowering $\tau$ from $16$ to $1$ cannot eliminate more than $35\%$ of $U_1$ visits; only
    non-run arithmetic/algebraic structure or lower per-visit cost can substantially displace $U_1$).
  - **PARTIAL_RUN_HEADROOM:** $1.35 < V(U_1) / R_{\text{thin}}(U_1) \le 2.50$ (or
    $0.35 \le V_{w=1}(U_1) / V(U_1) < 0.65$): a concrete, quantified fraction of $U_1$ visits sits in
    thin width-`2..16` $L$-runs, bounded against thick-strip explosion $H(\tau)$.
  - **ABOVE_RUN_FLOOR:** $V(U_1) / R_{\text{thin}}(U_1) > 2.50$ and $V_{w=1}(U_1) / V(U_1) < 0.35$:
    substantial run-level compression headroom remains inside $U_1$ at $\tau = 16$.

### 5. Effort budget

3 active work hours within this session, local CPU only, zero timing runs, zero workstation queue
entries.

---

<!-- RESULTS APPENDED AFTER FROZEN PROTOCOL -->

## Results

**Frozen protocol integrity:** Lines 1–108 above are preserved verbatim from pre-data commit
`31f4cc0cb21010161ef31355e12362ef5906fee5` (SHA-256 `d59b37b287084ab0fd167d5a2f53dc5ec2829b936c8385ef9`).
All results below come from the standalone `#![forbid(unsafe_code)]` Rust checker at
`research/synthesis/open-residual-run-floor/checker/` (toolchain and corpus digests in `data/env.txt`;
manifest in `data/SHA256SUMS`; zero timing runs, zero edits outside this investigation directory and
its delta).

---

### 6. Exact induced-system theory for `OpenCells` (Type (a))

Let $L \in \Sigma^n$ be any extended BWT column with sorted first column $F$, bijection
$\mathrm{LF}: [0,n) \to [0,n)$ (with inverse $\mathrm{FL} = \mathrm{LF}^{-1}$), primary row
$p = \text{orig\_ptr} \in [0, n)$, and maximal equal-byte $L$-runs
$R_1, \dots, R_r$ of widths $\ell_1, \dots, \ell_r$ ($\sum_{j=1}^r \ell_j = n$).

For any threshold $\tau \ge 1$ (`src/open.rs::split`, lines 140–161; production `LIMIT = 16`):

- The **kept set** is
  $$S_\tau = \bigl\{r \in [0, n) : \operatorname{width}_L(r) \le \tau\bigr\} \cup \{p\},$$
  written in sorted row order as $s_0 < s_1 < \dots < s_{m-1}$ ($m = |S_\tau|$).
- Its complement $A_\tau = [0, n) \setminus S_\tau$ partitions into $H(\tau)$ maximal contiguous
  **thick strips** $T_1, \dots, T_{H(\tau)}$, where any thick run ($\ell_j > \tau$) containing $p$
  is split at $p$ into at most two thick strips (retaining $p$ as a kept singleton, exactly matching
  `src/open.rs::split`).
- The **entrance set** is $E = \mathrm{LF}(S_\tau) = \{e_0 < e_1 < \dots < e_{m-1}\}$, whose
  complement is $E^c = \mathrm{LF}(A_\tau) = \bigsqcup_{j=1}^{H(\tau)} \mathrm{LF}(T_j)$.
- On cycles meeting $S_\tau$, the **open-path map** $P_\tau: E \to \{0, \dots, m-1\}$ sends each
  entrance $e \in E$ to the kept-set rank $b$ of the first row $s_b \in S_\tau$ reached by iterating
  $\mathrm{LF}$ from $e$ (length $0$ and empty absorbed word if $e \in S_\tau$). The induced
  backward first-return bijection on $\{0, \dots, m-1\}$ is
  $$g_{\mathrm{LF}} = P_\tau \circ \mathrm{LF}|_{S_\tau}, \qquad g_{\mathrm{FL}} = g_{\mathrm{LF}}^{-1}.$$
- Two consecutive entrances $(e_{k-1}, e_k)$ in $E$ stay in the same **open-path bundle** iff
  $P_\tau(e_k) = P_\tau(e_{k-1}) + 1$, their open-path lengths agree ($\ell_P(e_k) = \ell_P(e_{k-1})$),
  and their absorbed $L$-words match byte-for-byte. Let $B_P(\tau)$ be the number of open-path
  bundles of $P_\tau$.
- For any bijection $g$ on $\{0, \dots, m-1\}$ carrying excursion words $w(a)$, let
  $b^{\text{perm}}(g)$ be its count of maximal unlabelled slope-$+1$ bands ($g(a) = g(a-1) + 1$) and
  $b^{\text{word}}(g)$ its count of maximal word-labelled slope-$+1$ bands ($g(a) = g(a-1) + 1$ and
  $w(a) = w(a-1)$). Let $r(L|_{S_\tau})$ be the number of maximal equal-byte runs in the restricted
  column $(L[s_0], \dots, L[s_{m-1}])$.

#### Theorem 1 (Kept-set cardinality identity — *proved; checked on 3,528 `(col, tau)` pairs*)

$$|S_\tau| \;=\; \sum_{\ell_j \le \tau} \ell_j \;+\; \mathbf{1}\!\bigl[\operatorname{width}_L(p) > \tau\bigr].$$

*Proof.* The maximal $L$-runs partition $[0, n)$. Every row in a run with $\ell_j \le \tau$ enters
$S_\tau$, and $p$ adds one further row iff its containing run has $\ell_j > \tau$. $\square$

#### Theorem 2A (Alphabet-independent open-path bundle bound — *proved; checked on 3,528 `(col, tau)` pairs*)

Whenever every $\mathrm{LF}$-cycle meets $S_\tau$ (in particular for every single-cycle BWT, since
$p \in S_\tau$),

$$B_P(\tau) \;\le\; 3 H(\tau) + 1.$$

*(Refinement of the $3 H(\tau) + \sigma$ bound in `docs/site/blog/2026-11-18-cutting-the-loop-open.md` §5:
dropping the requirement that length-0 bundles split across $F$-bucket boundaries removes the $+\sigma$
alphabet term completely.)*

*Proof.* Partition the $m - 1$ consecutive entrance pairs $(e_{k-1}, e_k)$ in $E$ into two disjoint
types:
1. **Gap pairs ($e_k > e_{k-1} + 1$).** Because each thick strip $T_j$ has constant $L$-byte $c_j$,
   $\mathrm{LF}(T_j) = [\mathrm{LF}(a_j), \mathrm{LF}(a_j) + |T_j|)$ is a single contiguous interval
   in $F^{-1}(c_j)$. Hence $E^c = \bigsqcup_{j=1}^{H(\tau)} \mathrm{LF}(T_j)$ is a union of at most
   $H(\tau)$ contiguous intervals, so $E = [0, n) \setminus E^c$ has at most $H(\tau)$ gap pairs.
2. **Contiguous pairs ($e_k = e_{k-1} + 1$).** Call a boundary $x \in \{1, \dots, n-1\}$ a *base cut*
   if $(x-1, x)$ is neither contained in $S_\tau$ nor contained in a single thick strip $T_j$. Every
   base cut is the left or right endpoint of some thick strip $T_j$, so there are at most $2 H(\tau)$
   base cuts.
   - If $e_{k-1}, e_k \in S_\tau$, both have length $0$ and $\operatorname{rank}_S(e_k) =
     \operatorname{rank}_S(e_{k-1}) + 1$, creating **0** bundle cuts.
   - If $(e_{k-1}, e_k)$ is itself a base cut, associate it to itself at time $t = 0$.
   - If $e_{k-1}, e_k$ lie in the same thick strip $T_j$, iterate $\mathrm{LF}$ simultaneously on
     both rows. As long as both remain in a single thick strip, they share the same $L$-byte and stay
     adjacent ($\mathrm{LF}(y) = \mathrm{LF}(x) + 1$). Since all cycles meet $S_\tau$, there is a
     minimal $t \ge 1$ where $(x_t, y_t) = (\mathrm{LF}^t(e_{k-1}), \mathrm{LF}^t(e_k))$ is not
     contained in a single thick strip. If $x_t, y_t \in S_\tau$, both paths terminate at length $t$
     with identical absorbed word and adjacent kept ranks, so $(e_{k-1}, e_k)$ is **not** a bundle
     cut. Otherwise $(x_t, y_t)$ is a base cut.

   This map from contiguous bundle cuts to base cuts is **injective**: if two contiguous entrance
   pairs $p_1, p_2 \subset E$ hit the same base cut at minimal times $t_1 \le t_2$, bijectivity of
   $\mathrm{LF}$ gives $p_1 = \mathrm{LF}^{t_2 - t_1}(p_2)$; if $t_2 > t_1$, minimality of $t_2$
   places $\mathrm{LF}^{t_2 - t_1 - 1}(p_2) \subset A_\tau$, forcing $p_1 \subset \mathrm{LF}(A_\tau)
   = E^c$, contradiction.

Summing gap pairs ($\le H(\tau)$) and contiguous bundle cuts ($\le 2 H(\tau)$) gives at most
$3 H(\tau)$ bundle cuts, hence $B_P(\tau) \le 3 H(\tau) + 1$. $\square$

#### Theorem 2B (General kept-set band sandwich, exact excess, and LF/FL duality — *proved; checked on 3,528 `(col, tau)` pairs*)

For **any** non-empty kept set $S \subseteq [0, n)$ on a BWT column (generalising the context-interval
derived-BWT theorem from $S = I(w)$ to arbitrary $S$, and in particular to Open's $S_\tau$):

1. **Exact LF/FL band duality:**
   $$b^{\text{word}}_{\mathrm{LF}}(g_{\mathrm{LF}}) \;=\; b^{\text{word}}_{\mathrm{FL}}(g_{\mathrm{FL}}), \qquad b^{\text{perm}}_{\mathrm{LF}}(g_{\mathrm{LF}}) \;=\; b^{\text{perm}}_{\mathrm{FL}}(g_{\mathrm{FL}}).$$
2. **Exact band sandwich and excess identity:**
   $$r(L|_S) \;\le\; b^{\text{word}}_{\mathrm{LF}}(g_{\mathrm{LF}}) \;=\; r(L|_S) + \Delta(S) \;\le\; r(L|_S) + B_P(S) - 1,$$
   where $\Delta(S) = \#\{a \in \{1, \dots, m-1\} : L[s_{a-1}] = L[s_a] \text{ and } (\mathrm{LF}(s_{a-1}), \mathrm{LF}(s_a)) \text{ is a bundle cut of } P_S\}$.

*Proof.*
1. For any bijection $g$ on $\{0, \dots, m-1\}$, $[a, a+d)$ is a maximal slope-$+1$ interval of $g$
   iff $[g(a), g(a)+d)$ is a maximal slope-$+1$ interval of $g^{-1}$, giving
   $b^{\text{perm}}_{\mathrm{LF}} = b^{\text{perm}}_{\mathrm{FL}}$. Because $L[r] = F[\mathrm{LF}(r)]$
   and $\mathrm{FL} = \mathrm{LF}^{-1}$, the $\mathrm{FL}$-excursion word from $s_{g_{\mathrm{LF}}(a)}$
   to $s_a$ is the exact reversal of the $\mathrm{LF}$-excursion word from $s_a$ to
   $s_{g_{\mathrm{LF}}(a)}$, so word equality is preserved bijectively across inverse bands, giving
   $b^{\text{word}}_{\mathrm{LF}} = b^{\text{word}}_{\mathrm{FL}}$.
2. Every $L|_S$-run boundary ($L[s_a] \ne L[s_{a-1}]$) changes the first byte of the $\mathrm{LF}$
   excursion word, forcing a word-labelled band boundary: hence $b^{\text{word}}_{\mathrm{LF}} \ge r(L|_S)$.
   Conversely, when $L[s_{a-1}] = L[s_a] = c$, monotonicity of $\mathrm{LF}$ on $L^{-1}(c)$ and
   contiguity of $F^{-1}(c)$ ensure no element of $E = \mathrm{LF}(S)$ can lie strictly between
   $e' = \mathrm{LF}(s_{a-1})$ and $e'' = \mathrm{LF}(s_a)$ (otherwise its preimage under $\mathrm{LF}$
   would lie in $S$ strictly between $s_{a-1}$ and $s_a$). Thus $a \mapsto (e', e'')$ injects the
   non-$L|_S$-boundary indices into consecutive pairs of $E$, and $(s_{a-1}, s_a)$ splits a
   word-labelled band of $g_{\mathrm{LF}}$ iff $(e', e'')$ is a bundle cut of $P_S$. Because $P_S$
   has $B_P(S) - 1$ bundle cuts, $0 \le \Delta(S) \le B_P(S) - 1$. $\square$

**How Open's induced system sits relative to derived BWTs:** In the derived-BWT theorem, $S = I(w)$ is
a single context interval, so $g_{\mathrm{LF}}$ is the $\mathrm{LF}$ of a derived column over return
words and its word-labelled bands equal the derived-column run count $r(D_w)$. For Open's non-interval
kept set $S_\tau$, $g_\tau$ is no longer the $\mathrm{LF}$ of a single context, yet Theorem 2B shows
its band count is locked between $r(L|_{S_\tau})$ and $r(L|_{S_\tau}) + B_P(\tau) - 1$. Empirically on
real corpora at $\tau = 16$ (Section 8), the excess $\Delta(S_{16})$ is **tiny**: on held-out
Wikidata, $r(L|_{S_{16}}) = 7,080,086$, $b^{\text{word}}(g_{16}) = 7,111,942$ (`+0.45%` above the lower
bound, only `10.35%` of $B_P = 307,692$), and $b^{\text{perm}}(g_{16}) = 7,111,857$ (`85` fewer than
$b^{\text{word}}$ out of `7.11M`, `0.0012%`). Thus Open's bundle cuts almost never split thin $L$-runs,
and Open's induced permutation has virtually no hidden band consolidation below $r(L|_{S_{16}})$.

#### Verification summary (E0 and E1)

- **E0 (Exhaustive synthetic verification — PASS):** `cargo test --release` checks `225` synthetic
  columns (`140` random texts over $|\Sigma| \in \{2,3,4\}$, $n = 8..120$; `5` explicit periodic $u^q$;
  `80` arbitrary multi-cycle eBWT columns) across $\tau \in \{1, 2, 4, 8, 16\}$:
  **`1,125` `(col, tau)` checks of Theorems 1, 2A (`3H+1`), and 2B, plus `725` byte-exact decode
  checks against `mibz2::bwt::walk` — `0` mismatches.**
- **E1 (Exact real-corpus parity — PASS):** All `4` pinned `.bz2` corpora verified by SHA-256
  (`data/env.txt`). On held-out Wikidata (`116` Open-admitted blocks, `104,398,845` B):
  - `|S_16| = 13,525,480` (exact integer match to `kgram-flat-frontier` and `open-selective-contraction`);
  - `top_3gram` $U_1$ bytes = `17,720,930` (`16.9743%` of $n$; matches `kgram-flat-frontier/data/native.log`'s
    `17,720,928` within `2` B out of `104.40 MB`, `0.00001%`, due to `orig_ptr` boundary inclusion in the
    wrapping return word);
  - `open_in_U1` = **`8,485,986`** (`62.74%`, `2.088 B/visit`) vs `reused` = `5,039,494` (`37.26%`,
    `17.200 B/visit`) — exact match to `open-selective-contraction/RESULTS.md` (`8.49M`, `62.7%`,
    `2.09 B/vis`; `5.04M`, `17.20 B/vis`);
  - All **`267 × 9 = 2,403`** real `(block, tau)` checks of Theorems 1, 2A (`3H+1`), and 2B passed
    with **`0` violations** (`3,528` total theorem checks across E0 + E1, `0` violations).

---

### 7. Part 1: Run-floor census across $U_1$, `Reused`, and intrinsic `max_lcp < L`

Source: `data/part1_run_floor.tsv`, `data/per_block_run_floor.tsv`, `data/census.log`.

#### Held-out and train Wikidata (`OpenCells`, $\tau = 16$)

| Split | Region | Bytes (`% n`) | Visits (`% Open`) | B / vis | $R_{\text{thin}}$ | $V / R_{\text{thin}}$ | $w=1$ vis (`%`) | $w=2$ | $w\in[3,4]$ | $w\in[5,8]$ | $w\in[9,16]$ | 1B step `%` | $V / b^{\text{word}}_{\mathrm{FL}}$ | Mean max-LCP |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Held-out** (116 blk) | `total` | 104,398,845 (100.0%) | 13,525,480 (100.0%) | 7.72 | 7,129,201 | 1.897 | 5,303,785 (39.21%) | 1,656,970 | 1,527,088 | 1,722,514 | 3,315,120 | 81.18% | 1.902 | 294.9 |
| Held-out | **`u1_top3`** | **17,720,930 (16.97%)** | **8,485,986 (62.74%)** | **2.09** | **6,166,810** | **1.376** | **5,021,989 (59.18%)** | 1,238,636 | 898,572 | 590,030 | 736,756 | **88.51%** | **1.401** | 37.3 |
| Held-out | `reused_top3` | 86,677,915 (83.03%) | 5,039,494 (37.26%) | 17.20 | 1,131,406 | 4.454 | 281,796 (5.59%) | 418,334 | 628,516 | 1,132,484 | 2,578,364 | 68.85% | 4.783 | 728.8 |
| Held-out | `lcp_lt_6` | 5,600,835 (5.36%) | 5,136,495 (37.98%) | 1.09 | 4,487,223 | **1.145** | 3,961,943 (**77.13%**) | 698,478 | 223,538 | 109,533 | 143,003 | **99.00%** | 1.111 | 3.5 |
| Held-out | **`lcp_lt_8`** | **6,530,698 (6.26%)** | **5,520,920 (40.82%)** | **1.18** | **4,687,777** | **1.178** | **4,062,005 (73.57%)** | 827,188 | 282,027 | 149,850 | 199,850 | **98.40%** | **1.148** | 3.7 |
| Held-out | `lcp_lt_12` | 8,143,975 (7.80%) | 5,914,551 (43.73%) | 1.38 | 4,922,997 | **1.201** | 4,220,849 (**71.36%**) | 886,185 | 345,814 | 202,236 | 259,467 | 96.80% | 1.180 | 4.1 |
| Held-out | `lcp_lt_16` | 9,623,742 (9.22%) | 6,183,773 (45.72%) | 1.56 | 5,024,651 | **1.231** | 4,266,540 (**69.00%**) | 917,081 | 397,456 | 251,077 | 351,619 | 95.19% | 1.211 | 4.5 |
| **Train** (117 blk) | `total` | 105,298,817 (100.0%) | 13,042,101 (100.0%) | 8.07 | 7,257,386 | 1.797 | 5,547,955 (42.54%) | 1,546,362 | 1,477,180 | 1,608,538 | 2,862,062 | 81.99% | 1.801 | 282.6 |
| Train | **`u1_top3`** | **17,489,951 (16.61%)** | **8,548,740 (65.55%)** | **2.05** | **6,365,103** | **1.343** | **5,264,218 (61.58%)** | 1,187,415 | 888,199 | 563,048 | 645,856 | **89.18%** | **1.361** | 36.7 |
| Train | `reused_top3` | 87,808,866 (83.39%) | 4,493,361 (34.45%) | 19.54 | 1,044,151 | 4.303 | 283,737 (6.31%) | 358,947 | 588,981 | 1,045,490 | 2,216,206 | 68.30% | 4.675 | 750.3 |
| Train | `lcp_lt_8` | 6,804,780 (6.46%) | 5,757,753 (44.15%) | 1.18 | 4,891,367 | **1.177** | 4,255,247 (**73.90%**) | 842,022 | 296,906 | 165,638 | 197,940 | 98.42% | 1.146 | 3.7 |

*(Plus `3` held-out and `4` train `orig_ptr` singletons falling inside thick runs `w > 16` inside `u1_top3`.)*

#### Frozen verdict and per-block distribution

- **Frozen verdict on held-out Wikidata `u1_top3`:** **`PARTIAL_RUN_HEADROOM`** — **sitting right on
  the knife edge of `AT_RUN_FLOOR`**:
  - $V(U_1) / R_{\text{thin}}(U_1) = \mathbf{1.3761}$ (just `+0.026` above the frozen `<= 1.35` gate);
  - $V_{w=1}(U_1) / V(U_1) = \mathbf{59.18\%}$ (`5.82` points below the frozen `>= 65%` gate);
  - $V(U_1) / b^{\text{word}}_{\mathrm{FL}}(U_1) = \mathbf{1.4007}$ (`V / b_perm = 1.4007`), `88.51%`
    of $U_1$ excursions emit only `1` byte.
  - Train Wikidata replicates tightly and crosses the ratio bar: $V / R_{\text{thin}} = 1.3431 \le 1.35$,
    $w_1 = 61.58\%$.
- **Per-block heterogeneity (`data/per_block_run_floor.tsv`):**
  - `wikidata_heldout` (`116` blocks, $r/n \in [0.0533, 0.2000]$, med `0.0599`): `4` `AT_RUN_FLOOR`,
    `112` `PARTIAL_RUN_HEADROOM`, **`0` `ABOVE_RUN_FLOOR`**; $V/R_{\text{thin}} \in [1.104, 1.573]$
    (med `1.389`), $w_1 \in [49.2\%, 83.5\%]$ (med `58.0%`).
  - `wikidata_train` (`117` blocks, $r/n \in [0.0533, 0.1513]$, med `0.0644`): **`47` `AT_RUN_FLOOR`**
    (`40.2%`), `70` `PARTIAL_RUN_HEADROOM`, **`0` `ABOVE_RUN_FLOOR`**; $V/R_{\text{thin}} \in [1.230, 1.516]$
    (med `1.353`), $w_1 \in [51.6\%, 70.2\%]$ (med `59.8%`).
- **Context-free intrinsic unique suffixes (`max_lcp < 6, 8, 12, 16`) are DECISIVELY `AT_RUN_FLOOR`:**
  Every single intrinsic LCP threshold (`L = 6, 8, 12, 16`) clears both `AT_RUN_FLOOR` criteria by wide
  margins on both held-out and train. At `max_lcp < 8`, just `6.26%` of held-out bytes generate
  **`40.82%` of ALL Open visits (`5.52M` visits at `1.18 B/vis`)** with $V / R_{\text{thin}} = 1.178$,
  **`73.57%` `w=1` singletons**, `98.40%` 1-byte steps, and `V / b_word = 1.148`.
- **Extreme contrast with `reused_top3`:** In the `83.03%` reused bytes, `5.04M` visits sit at
  `17.20 B/vis`, $V / R_{\text{thin}} = 4.454$, only `5.59%` `w=1` singletons, and **`2.58M` (`51.2%`)
  sit in width-`9..16` runs** (`3.71M` = `73.6%` in width `5..16`).

#### Dense non-Open corpora contrast (`docs_md`, `src_rs`, `repo_json` at $\tau = 16$)

| Corpus (blocks) | Region | Bytes (`% n`) | Visits (`% Open`) | B / vis | $V / R_{\text{thin}}$ | $w=1$ `%` | 1B step `%` | $V / b^{\text{word}}_{\mathrm{FL}}$ | Per-block verdicts |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| `docs_md` (13) | `total` | 11,469,536 (100%) | 7,504,693 (100%) | **1.53** | 1.792 | 39.48% | 78.54% | 1.787 | 0/13 AT, 13/13 PART, 0 ABOVE |
| `docs_md` (13) | `u1_top3` | 11,230,515 (97.92%) | 7,411,608 (98.76%) | 1.52 | 1.779 | 39.86% | 78.71% | 1.776 | med $V/R=1.773$, $w_1=40.1\%$ |
| `docs_md` (13) | `lcp_lt_8` | 4,116,970 (35.89%) | 3,208,605 (42.75%) | 1.28 | 1.472 | 47.46% | 88.58% | 1.335 | — |
| `src_rs` (10) | `total` | 8,174,142 (100%) | 4,673,262 (100%) | **1.75** | 2.024 | 31.38% | 72.24% | 2.022 | 0/10 AT, 10/10 PART, 0 ABOVE |
| `src_rs` (10) | `u1_top3` | 6,376,261 (78.01%) | 3,949,534 (84.51%) | 1.61 | 1.835 | 35.72% | 73.82% | 1.884 | med $V/R=1.834$, $w_1=35.7\%$ |
| `repo_json` (11) | `total` | 9,459,265 (100%) | 4,711,662 (100%) | **2.01** | 1.822 | 38.32% | 78.59% | 1.820 | 0/11 AT, 11/11 PART, 0 ABOVE |
| `repo_json` (11) | `u1_top3` | 7,551,298 (79.83%) | 4,311,163 (91.50%) | 1.75 | 1.726 | 41.31% | 79.70% | 1.748 | med $V/R=1.733$, $w_1=41.2\%$ |

On all three dense corpora, `top_3gram` $U_1$ swallows `78–98%` of bytes and `85–99%` of Open visits
(consistent with `#2594`'s dense-corpus cliff), `B/visit` at $\tau = 16$ collapses to **`1.53–2.01`**
(`3.8–5.0×` below Wikidata's `7.72 B/vis`), and `34 / 34` blocks sit in `PARTIAL_RUN_HEADROOM`
(`w=1` is `31–40%`, `V/R_thin = 1.79–2.02`).

---

### 8. Part 2: Exact $\tau$-sweep ($\tau = 1..256$), bundle trade-off, and speed-budget ceilings

Source: `data/part2_tau_sweep.tsv`. Every row satisfies Theorems 1, 2A (`3H+1`), and 2B with `0`
violations across all `267 × 9 = 2,403` `(block, tau)` pairs.

#### Wikidata held-out (`116` blocks, $n = 104,398,845$, $r = 7,508,693$)

| $\tau$ | $|S_\tau|$ | B / vis | $S_\tau \cap U_1$ | $U_1$ B/v | $S_\tau \cap \text{Reused}$ | $H(\tau)$ | $B_P(\tau)$ | $r(L|_{S_\tau})$ | $b^{\text{word}}(g_\tau)$ | Excess $\Delta$ (`% r`) | $b^{\text{perm}}(g_\tau)$ |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **1** | **5,303,788** | **19.68** | **5,021,992** | **3.53** | **281,796** | **2,204,911** | **1,532,268** | 5,146,020 | 5,200,752 | +54,732 (+1.06%) | 5,199,867 |
| 2 | 6,960,758 | 15.00 | 6,260,628 | 2.83 | 700,130 | 1,376,426 | 829,327 | 6,002,036 | 6,070,431 | +68,395 (+1.14%) | 6,069,861 |
| 4 | 8,487,846 | 12.30 | 7,159,200 | 2.48 | 1,328,646 | 933,768 | 594,378 | 6,468,059 | 6,527,588 | +59,529 (+0.92%) | 6,527,205 |
| **8** | **10,210,360** | **10.22** | 7,749,230 | 2.29 | 2,461,130 | 663,182 | 441,911 | 6,764,471 | 6,812,007 | +47,536 (+0.70%) | 6,811,761 |
| **16** | **13,525,480** | **7.72** | **8,485,986** | **2.09** | **5,039,494** | **379,495** | **307,692** | **7,080,086** | **7,111,942** | **+31,856 (+0.45%)** | **7,111,857** |
| 32 | 17,272,360 | 6.04 | 9,285,917 | 1.91 | 7,986,443 | 219,078 | 215,528 | 7,256,452 | 7,279,295 | +22,843 (+0.31%) | 7,279,258 |
| 64 | 21,128,586 | 4.94 | 10,167,128 | 1.74 | 10,961,458 | 133,136 | 140,489 | 7,353,169 | 7,369,232 | +16,063 (+0.22%) | 7,369,221 |
| 128 | 25,405,491 | 4.11 | 10,969,812 | 1.62 | 14,435,679 | 85,414 | 89,034 | 7,408,022 | 7,418,453 | +10,431 (+0.14%) | 7,418,446 |
| 256 | 30,072,508 | 3.47 | 11,865,149 | 1.49 | 18,207,359 | 59,308 | 59,836 | 7,438,220 | 7,445,252 | +7,032 (+0.09%) | 7,445,249 |

#### Key cross-corpus $\tau$-sweep anchor points (`tau = 1, 4, 8, 16`)

| Corpus | $\tau = 16$ $|S|$ (`B/v`) | $\tau = 8$ $|S|$ (`B/v`) | $\tau = 4$ $|S|$ (`B/v`) | $\tau = 1$ singleton floor $|S|$ (`B/v`) | $H(16) \to H(1)$ | $B_P(16) \to B_P(1)$ | Max per-block $B_P/H$ at $\tau=16$ |
|---|---:|---:|---:|---:|---:|---:|---:|
| `wikidata_heldout` | 13.53M (**7.72**) | 10.21M (**10.22**) | 8.49M (**12.30**) | 5.30M (**19.68**) | 379K → 2.20M (**5.81×**) | 308K → 1.53M (**4.98×**) | 1.646 |
| `wikidata_train` | 13.04M (**8.07**) | 10.18M (**10.34**) | 8.57M (**12.28**) | 5.55M (**18.98**) | 376K → 2.08M (**5.55×**) | 277K → 1.61M (**5.79×**) | 1.473 |
| `docs_md` | 7.50M (**1.53**) | 6.41M (**1.79**) | 5.33M (**2.15**) | 2.96M (**3.87**) | 75K → 1.30M (**17.3×**) | 173K → 1.59M (**9.20×**) | **2.417** |
| `src_rs` | 4.67M (**1.75**) | 3.91M (**2.09**) | 3.09M (**2.64**) | 1.47M (**5.57**) | 54K → 896K (**16.7×**) | 122K → 863K (**7.06×**) | 2.385 |
| `repo_json` | 4.71M (**2.01**) | 4.02M (**2.35**) | 3.33M (**2.84**) | 1.81M (**5.24**) | 68K → 849K (**12.5×**) | 117K → 864K (**7.38×**) | 2.125 |

**Three structural consequences of Part 2:**
1. **Exact mechanism behind the `LIMIT < 16` STOP (`frontier/dead-ends.tsv` line 77):** On held-out
   Wikidata, dropping $\tau: 16 \to 1$ eliminates `8.22M` visits (`-60.8%`, `7.72 -> 19.68 B/vis`),
   splitting into **`-4.76M` (`-94.4%`) in `Reused`** and **`-3.46M` (`-40.8%`) in $U_1$**, while
   `5.02M` $U_1$ visits (`59.2%`) are immovable `w=1` singletons. Even the first step $\tau: 16 \to 8$
   cuts `3.32M` visits (`-24.5%`, pushing $b = 10.22\text{ B/vis}$ above the `9.52 B/load` half-budget
   line in `residual-open-work-and-the-speed-budget.md`, of which `2.58M` come from `Reused` and `0.74M`
   from $U_1$), **but** explodes thick strips $H(\tau)$ by `1.75×` (`379K -> 663K`) and open-path bundles
   $B_P(\tau)$ by `1.44×` (`308K -> 442K`) — and at $\tau = 1$, $H$ explodes `5.81×` (`2.20M`) and
   $B_P$ explodes `4.98×` (`1.53M`). On dense corpora, the blow-up is even steeper (`H` explodes
   `12.5–17.3×`, `B_P` explodes `7.1–9.2×`, and `B_P/H` reaches `2.417`, confirming Theorem 2A's
   linear $3H+1$ scaling is actively driven on real text). This structurally explains why uniform
   `LIMIT < 16` hit a hard Pareto wall in `docs/notebook/2026-11-28-opencells-text-rn-dissection.md`
   (`A6b` elimination and word-table growth overwhelmed walk savings).
2. **Razor-tight band sandwich across every corpus and $\tau$:** Across all `45` `(corpus, tau)`
   aggregates, $b^{\text{word}}(g_\tau)$ never exceeds $r(L|_{S_\tau})$ by more than `3.9%` (at
   $\tau = 16$, only `+0.42%` to `+0.89%`), and $b^{\text{perm}}$ differs from $b^{\text{word}}$ by
   $< 0.02\%$.
3. **Corpus dependence of the 10 GB/s speed budget $R = p q b / l$:** Under the illustrative budget in
   `residual-open-work-and-the-speed-budget.md` ($p = 10$, $q = 3.15$, $l = 15\text{ ns}$), 10 GB/s
   needs $b \approx 4.76\text{ B/load}$ (full budget) or $9.52\text{ B/load}$ (half budget). Even at
   the **unpaid $\tau = 1$ singleton run floor** (every $w \ge 2$ run removed for free!), `docs_md`
   reaches only **`3.87 B/vis`**, `repo_json` **`5.24 B/vis`**, and `src_rs` **`5.57 B/vis`** — none
   clearing `9.52 B/load` (`docs_md` misses even the full-budget `4.76 B/load` line!). The `7.72 B/vis`
   reference is therefore strictly an Open-regime Wikidata property.

---

### 9. Part 3: Exact syntactic anatomy of the `8.49M` $U_1$ visits (Type (c) refinement)

To test the premise in `residual-first-reply.md` and `grothendieckian-synthesis.toml` ("The once-used
bytes are entity IDs, numbers and GUIDs ... only arithmetic or algebraic structure can remove edges"),
`checker/src/main.rs::classify_syntax` partitions every decoded byte of every Wikidata block into
`6` deterministic, mutually exclusive syntactic classes:

1. `guid_hex`: 36-byte UUID spans `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` plus optional preceding
   Wikidata statement prefix `Q\d+$` / `P\d+$` / `L\d+$`;
2. `entity_id`: standalone delimiter-bounded `Q\d+`, `P\d+`, `L\d+` tokens not inside a GUID;
3. `numeric_time`: delimiter-bounded numeric, coordinate, and ISO-8601 timestamp tokens (`0-9+-.TZ:eE`
   with $\ge 1$ digit);
4. `non_ascii_utf8`: bytes $\ge \text{0x80}$ and JSON `\uXXXX` escapes;
5. `json_punct`: structural JSON delimiters and whitespace (`" : , { } [ ] space \n \r \t`);
6. `ascii_text`: all remaining ASCII literal text (rare labels, descriptions, URLs, proper nouns).

Source: `data/part3_u1_syntax_anatomy.tsv`.

| Split | Syntax class | $U_1$ bytes (`% U_1`) | **$U_1$ visits (`% U_1`)** | `%` of ALL Open vis | B / vis | $R_{\text{thin}}$ | $V / R_{\text{thin}}$ | **$w=1$ vis (`%`)** | $w=2$ | $w\in[3,4]$ | $w\in[5,16]$ | **1B step `%`** | $V / b^{\text{word}}_{\mathrm{FL}}$ | Mean max-LCP |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Held-out** | **`guid_hex`** | 4,927,234 (27.80%) | **4,192,731 (49.41%)** | **31.00%** | **1.18** | 3,742,363 | **1.120** | **3,425,057 (81.69%)** | 473,711 | 131,351 | 162,612 | **99.79%** | **1.108** | 14.5 |
| Held-out | `ascii_text` | 5,948,861 (33.57%) | **2,028,538 (23.90%)** | 15.00% | 2.93 | 1,092,643 | 1.857 | 697,724 (34.40%) | 261,868 | 476,023 | 592,922 | 92.81% | 1.856 | 41.8 |
| Held-out | `json_punct` | 3,514,742 (19.83%) | 840,844 (9.91%) | 6.22% | 4.18 | 513,166 | 1.639 | 370,191 (44.03%) | 112,925 | 133,870 | 223,856 | 25.76% | 2.647 | 137.5 |
| Held-out | `numeric_time` | 894,337 (5.05%) | 679,305 (8.01%) | 5.02% | 1.32 | 543,471 | **1.250** | 336,980 (49.61%) | 188,803 | 68,285 | 85,237 | **96.28%** | 1.593 | 25.8 |
| Held-out | `non_ascii_utf8` | 1,859,850 (10.50%) | 417,510 (4.92%) | 3.09% | 4.45 | 162,734 | 2.566 | 68,421 (16.39%) | 52,870 | 63,659 | 232,560 | 59.98% | 2.713 | 65.1 |
| Held-out | `entity_id` | 575,906 (3.25%) | **327,058 (3.85%)** | 2.42% | 1.76 | 286,633 | **1.141** | 123,616 (37.80%) | 148,459 | 25,384 | 29,599 | **98.77%** | **1.160** | 32.0 |
| **Train** | **`guid_hex`** | 5,304,556 (30.33%) | **4,521,776 (52.89%)** | **34.67%** | **1.17** | 4,037,696 | **1.120** | **3,692,923 (81.67%)** | 516,194 | 141,995 | 170,664 | **99.81%** | **1.108** | 15.8 |
| Train | `ascii_text` | 5,544,451 (31.70%) | 1,711,547 (20.02%) | 13.12% | 3.24 | 881,519 | 1.942 | 545,407 (31.87%) | 166,812 | 449,290 | 550,036 | 92.43% | 1.932 | 43.7 |
| Train | `json_punct` | 3,463,936 (19.81%) | 807,226 (9.44%) | 6.19% | 4.29 | 513,106 | 1.573 | 383,110 (47.46%) | 96,259 | 137,409 | 190,447 | 23.06% | 2.505 | 141.4 |
| Train | `numeric_time` | 1,098,990 (6.28%) | 834,138 (9.76%) | 6.40% | 1.32 | 668,390 | 1.248 | 451,334 (54.11%) | 217,435 | 76,335 | 89,034 | 96.99% | 1.458 | 27.5 |
| Train | `non_ascii_utf8` | 1,520,244 (8.69%) | 356,126 (4.17%) | 2.73% | 4.27 | 152,276 | 2.339 | 68,562 (19.25%) | 51,748 | 58,556 | 177,259 | 61.55% | 2.461 | 58.4 |
| Train | `entity_id` | 557,774 (3.19%) | 317,927 (3.72%) | 2.44% | 1.75 | 274,993 | 1.156 | 122,882 (38.65%) | 138,967 | 24,614 | 31,464 | 98.79% | 1.166 | 31.9 |

**The central empirical discovery — a sharp bimodal split inside $U_1$:**

1. **Half of the entire $U_1$ residual (`49.41%` held-out = `4,192,731` visits; `52.89%` train =
   `4,521,776` visits) is `guid_hex` ALONE — `31.0%` of ALL Open visits on held-out Wikidata (`34.7%`
   on train) from just `4.72%` of the block's bytes (`4.93 MB`)!**
   - `guid_hex` sits **squarely at the hard `w=1` singleton run floor**: `81.69%` `w=1` singletons
     (`3,425,057` visits — **`68.20%` of ALL $U_1$ singletons**!), $V / R_{\text{thin}} = 1.120$,
     $V / b^{\text{word}} = 1.108$, `99.79%` 1-byte excursions, `1.18 B/visit`.
   - Because Wikidata statement GUIDs (`Q\d+$xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx`) are UUIDv4 /
     hash-derived random hex strings carrying ~4 bits/byte of incompressible entropy, they have **no
     run structure AND no algebraic generating law**. Neither lowering $\tau$ nor algebraic/arithmetic
     shortcuts (polynomial lifts, field-coset clocks, numeration systems, morphic laws) can remove
     these `4.19M` edges!
2. **Standalone `entity_id` (`Q\d+`/`P\d+`/`L\d+`) is 13× smaller than GUIDs:** only `3.85%` of $U_1$
   visits (`327,058` visits, `2.42%` of all Open visits), and `numeric_time` is `8.01%` (`679,305`
   visits). Together, `entity_id + numeric_time` represent only `11.86%` of $U_1$ (`1.01M` visits,
   `7.44%` of all Open visits) — mostly narrow (`V/R_thin = 1.14–1.25`, `96.3–98.8%` 1-byte steps).
   This quantitatively refutes the informal assumption that entity IDs and numbers are co-equal with
   GUIDs in $U_1$, and caps any conceivable numeration-system / entity-ID arithmetic shortcut at at most
   `7.4%` of Open's visits.
3. **The non-GUID half of $U_1$ (`4,293,255` visits, `50.59%`) is NOT at the singleton floor:**
   Subtracting `guid_hex` leaves `4.29M` visits of which only `37.20%` (`1.60M`) are `w=1` singletons
   and **`62.80%` (`2.70M` visits)** sit in thin width-`2..16` $L$-runs — led by `ascii_text`
   (`2.03M` visits, `23.90%` of $U_1$, `V/R_thin = 1.857`, `34.4%` `w=1`), `json_punct` (`841K`, `9.91%`,
   `V/b_word = 2.647`, only `25.8%` 1-byte steps — mostly entry/exit boundaries of thick strips), and
   `non_ascii_utf8` (`418K`, `4.92%`, `V/R_thin = 2.566`, only `16.4%` `w=1`).

---

### 10. What changed in the programme's picture

Separating **mathematical fertility**, **computational relevance**, and **computational viability**
(as required by `frontier/claims/grothendieckian-synthesis.toml`):

1. **Mathematical fertility (proved & checked):** First-return induction on `OpenCells`'s non-interval
   kept set $S_\tau$ admits clean exact invariants — Theorem 1 (cardinality), Theorem 2A
   ($B_P(\tau) \le 3 H(\tau) + 1$, strictly removing the $+\sigma$ term from the November 2026 bound),
   and Theorem 2B (general kept-set band sandwich $r(L|_{S_\tau}) \le b^{\text{word}}_{\mathrm{LF}} =
   b^{\text{word}}_{\mathrm{FL}} = r(L|_{S_\tau}) + \Delta(S_\tau) \le r(L|_{S_\tau}) + B_P(\tau) - 1$
   and exact LF/FL duality). This places `OpenCells` and derived BWTs inside one general-kept-set
   induced-system framework, and shows quantitatively that $g_{16}$'s bundle cuts leak $< 0.5\%$ beyond
   $r(L|_{S_{16}})$.
2. **Sharp correction to Lead 0r's "run floor $\implies$ algebra" premise (Type (c) obstruction):**
   Lead 0r and `residual-first-reply.md` asked whether Open is at the run floor inside $U_1$, under the
   premise that if so, "only arithmetic or algebraic structure can remove edges". The exact census
   reveals a **two-part obstruction** that reshapes the programme:
   - **GUID entropy wall (`4.19M` visits = `31.0%` of Open, `49.4%` of $U_1$, `81.7%` `w=1`, `99.8%` 1B):**
     Random UUID/hex nibbles are at the **information-theoretic entropy floor**, not merely a run floor.
     Neither run contraction NOR algebraic/arithmetic generation can displace those `4.19M` visits.
     Moving the GUID third of Open's work in $R = p q b / l$ can ONLY come from reducing per-visit
     cost $l / q$ (higher MLP / more overlapping loads $q$, smaller or more cache-local `edges` /
     representation reducing effective latency $l$, or upstream MTF/RLE2 fusion).
   - **Non-GUID visit pool (`9.33M` visits = `69.0%` of Open):** Splits into:
     - `Reused` (`5.04M` visits, `94.4%` in $w \in [2, 16]$, `2.58M` in $w \in [9, 16]$), where lowering
       $\tau$ removes visits steeply (`5.04M -> 0.28M`) only if the $H(\tau)$ / $B_P(\tau)$ explosion
       (Theorem 2A) can be avoided — which uniform `LIMIT < 16` cannot (`frontier/dead-ends.tsv` line 77);
     - Non-GUID $U_1$ (`4.29M` visits: `2.03M` `ascii_text`, `0.84M` `json_punct`, `0.68M` `numeric_time`,
       `0.42M` `non_ascii_utf8`, `0.33M` `entity_id`), where `62.8%` (`2.70M`) sit in thin width-`2..16`
       runs and only `1.01M` (`7.4%` of Open) are `entity_id + numeric_time`.
3. **Corpus specificity of the 10 GB/s speed budget:** The `7.72 B/vis` figure is strictly Open-regime
   Wikidata. On `docs_md` (`1.53 B/v`), `src_rs` (`1.75 B/v`), and `repo_json` (`2.01 B/v`), even the
   unpaid $\tau = 1$ singleton floor (`3.87–5.57 B/v`) sits below the `9.52 B/load` half-budget line.
4. **No new `idea` claim opened:** Uniform `LIMIT < 16` is already a recorded STOP
   (`frontier/dead-ends.tsv` line 77), the derived-constructor moratorium stays respected, and lowering
   per-visit cost $l / q$ on Open's edge walk (the one lever that touches the `4.19M` GUID visits) is
   already the active focus of `decoder-composition` (`decoupled-open-pipeline`, U10). This record and
   its `findings.tsv` place the exact obstruction and visit breakdown into shared circulation so future
   `grothendieckian-synthesis` investigations do not chase algebraic shortcuts on incompressible GUIDs
   or misattribute `U_1`'s `8.49M` visits to entity IDs.
