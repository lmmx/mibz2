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
