# Results: Evolving Inverse During Huffman, MTF/RLE2, and Run Formation

**Investigation:** `grothendieckian-synthesis--evolving-inverse-run-formation`  
**Mechanism:** `mtf-arrival-wavefront-signed-fifo-evolving-inverse`  
**Base master:** `5082827648e8b9a2facb8bf51c7413d2abe0e286`  
**Corpus pin:** Wikidata 431 blocks / 233 large blocks (`> 500,000` rows, `209,697,662` inverse bytes, `209,700,196` decoded bytes; `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` from `origin/bench-data@a0692452b67e`).

---

## 1. Executive Summary

Tracing the inverse BWT upstream into Huffman interpretation, MTF/RLE2 decoding, and run formation yields **one sharp causal-horizon obstruction** and **two exact executable pass-eliminating constructions** (all verified byte-for-byte against `bzip2 -dc` on all 431 Wikidata blocks and under ASan+UBSan):

1. **Pre-`EOB` Causal Horizon (Sharp Obstruction, `horizon_witness.cpp`):**  
   Before `EOB`, the **maximal** online-certifiable subgraph of $\mathrm{LF}$ is the minimum-symbol $a_0$-closure ($C[a_0]=0$, $Y_k = O_k \subseteq [0, x_k+w_k)$). On the 233 large Wikidata blocks this resolves only **`10,749 / 209,697,662` slots (`0.0051%`)**, **`3,176 / 15,141,602` runs (`0.0210%`)**, and certifies only **`234 / 209,697,662` trailing output bytes** (`465` across all 431 blocks). For every letter $a > a_0$, **zero** contacts, **zero** two-stack $F/B$ directions (`326bdb12`), **zero** solitary-side reductions (`db7b759f`), and **zero** incremental-disclosure joins (`7f0f274b`) are certifiable before `EOB` — witnessed constructively by 180 primitive single-cycle BWT twin pairs (including equal-length twins sharing `n - 2` of `n` bytes) and exhaustively over all 742 primitive binary BWTs of length $n \le 12$. Hence **no online bzip2 decoder can eliminate the `EOB` barrier or compress non-$a_0$ state below $\Omega(r)$ across `EOB`**.

2. **$X$-Order 256-Signed-FIFO-Queue Wavefront Disclosure (`wavefront_fifo.hpp`, `verify_wavefront.cpp`):**  
   Once the $\sigma \le 256$ bucket bases $C[0..\sigma)$ arrive, running incremental disclosure (`7f0f274b`) strictly in **MTF/RLE2 arrival order ($X$-order)** collapses the entire active exterior response to at most $\sigma \le 256$ **mutually exclusive signed doubly-linked FIFO queues** $(Q_X[b], Q_Y[b])$. Every strip performs only $O(1)$ head pops, $O(1)$ in-place doubly-linked partner splits, $O(1)$ tail coalescing of retained ports, and $O(1)$-per-band division on self-feedback ($a == b^*$).  
   - **Eliminated completely:** run sorting, predecessor search trees, all **`8,299,426` predecessor bitmap probes** of `7f0f274b`, and flat `g.Y` materialization.
   - **Real Wikidata cost (233 large blocks, byte-exact on all 431 blocks):**
     - Primary-only ($\tau=0$): **`30,900,300` joins** (`2.04`/run), `1,487` bucket-boundary splits, `599` feedback divisions, peak **`50,870` live bands**, `233` complete inverse words.
     - Coalesced Open thick-strip ($\tau=16$): **`2,862,857` internal joins** (`3.79`/thick strip), peak **`6,125` live bands** (**`< 200 KiB`**, L2-resident!), `6,962,595` thin-run-granularity reports.
   - **Three-Way Complexity Separation (`xorder_adversary.cpp`):**
     - **Escapes** the solitary-side all-orders obstruction (`13e405de`): at $k=m=257, n=66{,}562, R=770$, solitary-side requires $\ge 66{,}561$ products whereas $X$-order 256-FIFO needs only **`4,071` joins** ($16.4\times$ fewer, $O(R\log R)$).
     - **Separated from Two-Stacks (`326bdb12`)** by a fixed 4-letter primitive BWT monotone-chain family $L_m$ ($n = m^2 + 6m, R \approx 5m$): at $m=256, R=1{,}280$, $X$-order 256-FIFO hits **`45,890` joins** (`34,686` under the `7f0f274b` strict-record law, $\Theta(R^2)$), while Two-Stacks stays $O(R\log R)$ (**`6,116` contacts, `2,947` rules, 6 levels**).

3. **Bucket-Threaded Direct-From-MTF Two-Stacks Round 0 (`direct_twostack.cpp`):**  
   Under strict bzip2 semantics (keeping Two-Stacks' worst-case $O(R + \sum \lceil\log_2 \lambda_i\rceil)$ guarantee), streaming raw MTF/RLE2 symbols directly into implicit $X$-order wires (`0..nx-1`) with singly-linked per-bucket $Y$ chains (`next_y`, `y_head/y_tail[256]`) eliminates `Block::runs`/`records` (`CAP=127` chop & re-merge), 256 dynamic `list[c]` vectors, flat `g.X`, and flat `g.Y` copy, while reproducing **every single Round-0..L contact, leg, rule, report, and decoded byte** of `326bdb12` identically across all 431 Wikidata blocks.

---

## 2. Exact Coordinate Availability & Causal-Horizon Theorem (Before `EOB`)

### Coordinate Ledger

| Stage | Immediately Exact Coordinates | Relative / Parameterized Coordinates | Strictly Late (Arrives Only at `EOB`) |
|---|---|---|---|
| **Block header** (before bit 0) | `block_crc`, `orig_ptr` $p$, `in_use` alphabet $\Sigma = \{a_0 < \dots < a_{\sigma-1}\}$, $C[a_0] = 0$, Huffman tables & `num_selectors` | $m \le 50 \cdot \text{num\_selectors}$ | Block length $n$, run count $R$, bucket bases $C[a_1], \dots, C[a_{\sigma-1}]$ |
| **MTF/RLE2 run $k = (a_k, w_k)$** | $X_k = [x_k, x_k+w_k)$, letter $a_k$, within-bucket $O_k = [o_k, o_k+w_k)$, exact per-bucket $Y$-order, marked slot $(k^*, p-x_{k^*})$, thin/thick class ($w_k \le \tau$), **exact $Y_k = O_k \subseteq [0, x_k+w_k)$ for $a_k = a_0$** | $Y_k = C[a_k] + O_k$ (rigid translation by single unknown scalar $C[a_k]$ for $a_k > a_0$); monotone lower bound $C_x^{\min}[a] = \sum_{b<a} o_x(b)$ | All contacts $(x \to \mathrm{LF}(x))$ for $L[x] > a_0$; global $Y$-alignment across buckets |
| **`EOB`** | Final $n$, $R$, all $C[a_1..\sigma-1]$ (256-entry prefix sum) | — | Nothing remains late |

### Theorem 1A (Maximal Online-Certifiable Subgraph: $a_0$-Closure)

Because $C[a_0] = 0$ is fixed from `in_use` before bit 0 and $o_k(a_0) + w_k \le x_k + w_k$ holds identically at every run $k$, every $a_0$-run's final target interval $Y_k = [o_k, o_k + w_k)$ lies strictly inside the already-decoded prefix $[0, x_k + w_k)$. Thus:
1. All outgoing $\mathrm{LF}$ contacts of $a_0$, all $a_0 \to a_0$ chains, and all first-exits from $a_0$ into earlier non-$a_0$ runs are **100% determined online at arrival**.
2. The **exact set of output bytes certifiable before `EOB`** is $L[p]$ (known once $x > p$) together with the maximal backward $a_0$-chain starting at $p$ up to and including the first non-$a_0$ byte (since every $a_0$-step satisfies $\mathrm{LF}(x) \le x$).

### Theorem 1B (Zero-Contact Certifiability Obstruction for All $a > a_0$)

Even restricted to **valid primitive (single-cycle) BWTs** with identical `in_use` $\Sigma = \{0, \dots, \sigma-1\}$, identical `orig_ptr` $p$, and identical prefix $L[0..t)$:
- **Infinite rotation twin family** (for every $\sigma \ge 2, m \ge 2$): $P = 1^m 2^m \cdots (\sigma-1)^m 0^m$ extended by $0^{d_1}$ vs $0^{d_2}$ where $\gcd(m+d_i, \sigma m + d_i) = 1$ gives two valid primitive BWTs whose $\mathrm{LF}$ maps are pure rotations by $m+d_1$ vs $m+d_2$, shifting every $C[a]$ ($a \ge 1$) by $d_2 - d_1 \ne 0$.
- **Equal-length twin family** (same $n$, shared prefix $t \ge n - 6$, suffixes over $\{0, \sigma-1\}$ with distinct zero-counts $z_1 \ne z_2$): because $\sigma - 1$ is maximal, adding $\sigma - 1$ shifts no $C[a]$ for $a < \sigma$, so $C^{(1)}[a] - C^{(2)}[a] = z_1 - z_2 \ne 0$ for **every** $a \in \{1, \dots, \sigma - 1\}$.
- **Consequence:** Before `EOB`, **every** prefix slot $x < t$ with $L[x] > a_0$ changes $\mathrm{LF}(x)$, Round-0 two-stack $F/B$ contact assignments flip, solitary-side junctions change, and incremental-disclosure $Y$-coordinates are undefined. Any single-pass exact decoder must retain $\Omega(r_{\text{non-}a_0})$ state across `EOB`.

### Measured Verification (`horizon_witness.cpp`, ASan+UBSan Clean)

- **Exhaustive small binary BWTs ($n = 4..12$):** `742` primitive binary BWTs, `115` ambiguous $t = n-2$ prefixes: **`0` $a_0$ violations**, **`0` invariant non-$a_0$ LF contacts** when $C[1]$ varies.
- **Constructive twins ($\sigma \in \{2..16\}, m \in \{3,5,7,11,17,23\}$):** `90` rotation twins + `90` equal-length twins — **180/180 PASS, 0 exceptions**. Concrete equal-length witness: $\sigma = 5, n = 39$, shared prefix $t = 37$ (last 2 bytes differ): `29/29` non-$a_0$ prefix slots change $\mathrm{LF}(x)$, `6` Round-0 two-stack $F/B$ runs flip direction.
- **Pinned Wikidata corpus (`431` all / `233` large blocks):**

| Scope | Blocks | Total Slots $n$ | Total Runs $R$ | $a_0$ Slots (%) | $a_0$ Runs (%) | $a_0 \to a_0$ | Verified $a_0$ Contacts | Certifiable Pre-`EOB` Output Bytes | Blocks with $L[p] = a_0$ |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| All Wikidata | 431 | 209,706,557 | 15,148,086 | 11,877 (`0.0057%`) | 3,897 (`0.0257%`) | 3 | 11,877 / 11,877 | 465 | 35 |
| Large (`>500k`) | 233 | 209,697,662 | 15,141,602 | 10,749 (`0.0051%`) | 3,176 (`0.0210%`) | 0 | 10,749 / 10,749 | **234** (`0.00011%`) | 1 |

---

## 3. $X$-Order 256-Signed-FIFO-Queue Wavefront Disclosure

### Theorem 2 (Signed-FIFO-Queue Collapse of $X$-Order Incremental Disclosure)

Let runs arrive strictly in $X$-order ($L$-order, $x = 0 \to n$), with bucket bases $C[0..256]$ known. Split any run crossing a bucket boundary $C[b]$ (at most $\sigma - 1 \le 255$ splits/block) or `orig_ptr` $p$. At any cursor $x$:
- The visited $X$-domain is the **single contiguous prefix** $[0, x)$, contributing $L_X[b] = \min(x, C[b+1]) - C[b]$ visited $X$-slots to bucket $b$.
- The visited $Y$-domain in bucket $b$ is the **single contiguous prefix** $[C[b], C[b] + L_Y[b])$ where $L_Y[b] = o_x(b)$.
- Therefore, in **every** bucket $b \in \Sigma$, the open exterior frontier is **one single contiguous interval** of width $|L_X[b] - L_Y[b]|$:
  - If $L_X[b] > L_Y[b]$: $Q_Y[b] = \emptyset$ and $Q_X[b]$ is a FIFO queue of open $X$-entrances covering $[C[b] + L_Y[b], C[b] + L_X[b])$.
  - If $L_Y[b] > L_X[b]$: $Q_X[b] = \emptyset$ and $Q_Y[b]$ is a FIFO queue of open $Y$-exits covering $[C[b] + L_X[b], C[b] + L_Y[b])$.
  - If $L_X[b] = L_Y[b]$: both are empty.
- **Asymmetry with $Y$-order:** In $Y$-order (lexicographic $F$-order), $D_Y = [0, y)$ is one interval, but $D_X$ is fragmented into $\Theta(R)$ disjoint intervals across all positions of letters $< a$. **Only $X$-order (MTF/RLE2 arrival order) collapses the exterior frontier to $\le \sigma$ mutually exclusive signed FIFO queues.**
- **Operations per strip $(b^*, a, w)$:**
  - Every match pops strictly from the **head** of $Q_Y[b^*]$ and the **head** of $Q_X[a]$.
  - Partial consumption splits the band in **$O(1)$** on both ends via direct doubly-linked handles (because translations are order-preserving, prefix $[0,\delta)$ stays immediately before suffix $[\delta, w)$ in the partner queue).
  - Self-feedback ($a == b^*$) with $w \ge q = |Q[a]|$ folds $k = \lfloor w/q \rfloor$ full laps by appending/prepending $a^k$ once per band in $Q[a]$, then rotating $w \bmod q$ slots.
  - Consecutive retained runs inside $b^*$ batch into one `process_ext_out` call, and pure external bands coalesce in $O(1)$ at queue tails.
  - At $x = n$, every $Q[b]$ is provably empty (`live_bands == 0`).

### Verification & Pinned Wikidata Measurements (233 Large Blocks, Byte-Exact on All 431 Blocks)

**Unit/Adversary ASan+UBSan verification (`verify_wavefront.cpp`):** `51,611` checks PASS (`49,104` exhaustive binary $n=2..11$, `2,500` random multi-alphabet $\sigma=2..20$, 900,000-slot feedback $L = 1\,0^{899999}$ in `2` joins / `1` div / `899,998` laps, periodic multi-cycle, and solitary-side obstructions).

**Wikidata 233 Large Blocks (`wfc_*` = coalesced external ports; `wf_*` = uncoalesced; all 431 blocks `cmp`-identical to `bzip2 -dc`):**

| Threshold $\tau$ | Variant | Internal Strips | Total Joins | Internal Joins | Partner Splits | Peak Live Bands | Reports | Report Volume | Grammar Nodes |
|--:|---|--:|--:|--:|--:|--:|--:|--:|--:|
| 0 | `wfc_0` (X-order FIFO) | 15,142,872 | 30,900,300 | 30,900,066 | 11,595,583 | 50,870 | 233 | 209,697,662 | 42,495,663 |
| 0 | `7f0f274b` Widest-First | ~15,141,851 | 15,886,785 | 15,886,785 | — | — | 233 | 209,697,662 | — (+ sort & pred. probes) |
| 0 | `326bdb12` / `dts_0` | 15,141,851 wires | 28,831,756 contacts | 11,059,664 legs | — | — | 233 | 209,697,662 | 8,203,944 path rules |
| 1 | `wfc_1` (X-order FIFO) | 4,291,356 | 19,419,288 | 13,104,749 | 11,504,977 | 26,471 | 6,815,254 | 150,036,744 | 20,139,433 |
| 4 | `wfc_4` (X-order FIFO) | 1,815,298 | 12,929,152 | 6,314,161 | 9,294,481 | 12,846 | 6,898,747 | 71,836,289 | 10,015,917 |
| 8 | `wfc_8` (X-order FIFO) | 1,286,540 | 11,320,609 | 4,580,994 | 8,636,153 | 9,217 | 6,936,998 | 50,650,496 | 7,357,790 |
| 16 | `wf_16` (uncoalesced) | 755,346 | 25,596,030 | 10,557,043 | 9,212,841 | 97,668 | 16,508,848 | 140,222,380 | 17,516,758 |
| 16 | **`wfc_16` (coalesced)** | **755,346** | **9,696,543** | **2,862,857** | **8,039,442** | **6,125** | **6,962,595** | **32,013,881** | **4,713,184** |
| 16 | `7f0f274b` Widest-First | 755,021 | 865,946 (+ 8,299,426 bitmap probes + sort) | 865,946 | — | — | 827,858 | 12,072,613 | — |
| 16 | `326bdb12` / `dts_16` | 1,817,569 wires | 2,610,449 contacts | 2,615,105 legs | — | — | 827,858 | 12,072,613 | 1,053,651 path rules |

Key structural observations on `wfc_16`:
- Coalescing external ports slashes peak live bands by **`15.9×`** (`97,668 -> 6,125`, `< 200 KiB` L2-resident!) and internal joins by **`3.69×`** (`10.56M -> 2.86M`, `3.79` internal joins per thick strip).
- The remaining `6.96M` reports (vs `827,858` maximal Open reports) arise because behind the wavefront (`Q[a]` in `MODE_X`), each arriving thin run of letter `a` pops directly from `Q_X[a]` at thin-run granularity (`~6.13M` direct thin-to-thin events). Notice this is **where `Open::wire_fwd_edges` writes its 26.57M thin rows anyway** — `wfc_16` eliminates the `8,299,426` predecessor bitmap probes and sorting of `7f0f274b`, trading them for `2.86M` $O(1)$ FIFO internal joins and direct thin-run-granularity emission.
- Bucket-boundary splits across all 233 large blocks at `t=0` total only `1,487` (`6.4`/block), with `599` self-feedback divisions (`621` folded laps).

### Three-Way Primitive-BWT Complexity Separation (`xorder_adversary.cpp`)

1. **Solitary-Side All-Orders Obstruction (`13e405de`, 11 letters, $R = 3k - 1$, $n = k^2 + 2k - 1$):**

| $k = m$ | $n$ | Runs $R$ | Solitary-Side Lower Bound (any order) | $X$-Order 256-FIFO Joins | Partner Splits | Peak Live Bands |
|--:|--:|--:|--:|--:|--:|--:|
| 5 | 34 | 14 | 33 | 33 | 0 | 7 |
| 65 | 4,354 | 194 | 4,353 | 946 | 419 | 123 |
| 257 | 66,562 | 770 | **66,561** ($\Theta(R^2)$) | **4,071** ($O(R\log R)$, $16.4\times$ smaller) | 2,007 | 418 |

2. **Sharp $X$-Order Quadratic Obstruction (4-letter primitive single-cycle BWT $L_m$, base $(1,2,3)^m (1^m 0)^m 0^{2m}$ + prefix cycle-joining swaps, $n = m^2 + 6m, R \approx 5m$):**

| $m$ | $n$ | Runs $R$ | Single Cycle | $X$-Order 256-FIFO Joins | $X$-Order `7f0f274b` Record Law | Widest-First `7f0f274b` Law | Two-Stacks Contacts | Two-Stacks Rules | Two-Stacks Levels |
|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| 8 | 112 | 40 | 1 | 91 | 90 | 58 | 107 | 37 | 3 |
| 16 | 352 | 80 | 1 | 267 | 246 | 141 | 238 | 90 | 3 |
| 32 | 1,216 | 160 | 1 | 886 | 750 | 368 | 544 | 222 | 4 |
| 64 | 4,480 | 320 | 1 | 3,156 | 2,526 | 1,149 | 1,205 | 522 | 4 |
| 128 | 17,152 | 639 | 1 | 11,871 | 9,149 | 3,562 | 2,747 | 1,266 | 5 |
| 256 | 67,072 | 1,280 | 1 | **45,890** ($\Theta(R^2)$) | **34,686** ($\Theta(R^2)$) | 12,943 | **6,116** ($O(R\log R)$) | **2,947** ($O(R\log R)$) | 6 |

This establishes a clean structural law: **$X$-order escapes the solitary-side all-orders obstruction (because $5j+1$ scrambles $X$-order into $O(\log k)$ strict records), but admits its own $\Theta(R^2)$ 4-letter primitive adversary (when $m$ unit bands in $Q_Y[1]$ are popped by $m$ sequential `1^m` strips separated by `0` singletons), where Two-Stacks (`326bdb12`) stays $O(R\log R)$.**

---

## 4. Bucket-Threaded Direct-From-MTF Two-Stacks Round 0 (`direct_twostack.cpp`)

Streaming raw MTF/RLE2 symbols (`b.entropy`) directly into implicit $X$-order wires (`0..nx-1`) and singly-linked per-bucket $Y$ chains (`x_next_y` / `in_next_y`, `y_head/y_tail[256]`) reproduces `326bdb12` **exactly on every single count and decoded byte** across all 431 Wikidata blocks (233 large blocks shown):

| Setting | MTF Runs | Round-0 Wires | Round-0 Contacts (% of Total) | All Wire States | Total Contacts | Legs | Transfer Rules | External Reports | Packed Writes | Packed Calls | Max Rounds | `cmp` vs `bzip2 -dc` |
|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|---|
| `dts_0` ($\tau=0$) | 15,141,602 | 15,141,851 | 18,477,718 (`64.1%`) | 23,345,563 | 28,831,756 | 11,059,664 | 8,203,944 | 233 | 37,329,526 | 11,351,284 | 6 | **431/431 EXACT** |
| `dts_16` ($\tau=16$) | 15,141,602 | 1,817,569 | 1,843,064 (`70.6%`) | 2,673,634 | 2,610,449 | 2,615,105 | 1,053,651 | 827,858 | 56,443,778 | 35,175,438 | 5 | **431/431 EXACT** |

Every total (`starting wires`, `all wire states`, `contacts`, `legs`, `transfer rules`, `external reports`, `writes`, `calls`, `max rounds`) is **bit-for-bit identical** to `research/foundations/two-stacks/README.md` (`326bdb12`).

---

## 5. Cost Ledger: True Elimination vs. Moving, Deferring, and Sharing

| Operation / Pass / Representation | Construction | True Disposition | Exact Explanation |
|---|---|---|---|
| `syms: Vec<u16>` buffer | Both (with `fused-scan-mtf`) | **Eliminated** | Huffman decodes directly into MTF/RLE2 run emission. |
| `records: Vec<u16>` + `CAP=127` chop & re-merge pass | Both A (`direct_twostack`) & B (`wavefront_fifo`) | **Eliminated** | Maximal runs `(a, w)` with `orig_ptr` split and thin/thick split are emitted once directly during MTF/RLE2. |
| 256 dynamic `list[c]` bucket vectors + flat `g.Y` copy + `g.X` array | Construction A (`direct_twostack`) | **Eliminated** (copy/vectors) + **Moved** (chaining) | Eliminates `list[256]` allocations, `g.X`, and the `g.Y` copy pass; **moves** 1 `int` link write (`next_y[k]`) per run into MTF/RLE2. |
| Run sorting + predecessor search trees + `8,299,426` bitmap probes (`7f0f274b`) | Construction B (`wavefront_fifo`) | **Eliminated** (data structures) + **Traded** (extra joins) | Eliminates all sorting and all predecessor queries by exploiting $X$-order's 256-signed-FIFO collapse; **trades** them for `+15.01M` extra joins at $\tau=0$ (`30.90M` vs `15.89M`) or `+2.00M` extra internal joins at $\tau=16$ (`2.86M` vs `0.87M`), and exposes a $\Theta(R^2)$ worst-case adversary ($L_m$). |
| `EOB` synchronization barrier + $\Omega(r_{\text{non-}a_0})$ cross-`EOB` state | Both (any exact bzip2 decoder) | **Cannot be eliminated (Deferred to `EOB`)** | Proved by Theorem 1B: `99.9949%` of Wikidata slots (`99.979%` of runs) have unobservable $C[a]$ until `EOB`. Online $a_0$-closure resolves only `0.0051%` of slots (`234` bytes). |
| Word spelling expansion (`42.5M` / `4.7M` SLP nodes vs `8.2M` / `1.05M` path rules) | Construction B (`wavefront_fifo`) | **Shared** (DAG word IDs) + **Deferred** (to evaluation) | Partner splits share word IDs in $O(1)$ without copying bytes; final byte emission is still deferred to post-`EOB` evaluation/walk. |
| Open's `outq` thin-run buffers behind the wavefront (`MODE_X`) | Construction B (`wfc_16`, future composition) | **Candidate Elimination** | Behind the wavefront (`Q[a]` in `MODE_X`), thin runs immediately pop waiting `ext_out` slots and could write `edges[m]` directly without buffering in `outq`; ahead of the wavefront (`MODE_Y`), thin runs still queue until $x$ reaches bucket $a$. |

---

## 6. Discriminating Next Question

No production speed claim or i9 workstation queue request is made here (this is a mathematical & algorithmic synthesis; C++20 reference implementations are unoptimized for SIMD/cache-line layout and not an apples-to-apples Open comparison).

The sharp discriminating question exposed by this work is:
> **In Open thick-strip mode ($\tau = 16$), `wfc_16` collapses the entire thick-strip construction into one L2-resident (`<= 6,125` bands, `< 200 KiB`) single-pass $X$-order sweep with `2.86M` $O(1)$ FIFO internal joins, zero sorting, and zero predecessor queries — while emitting `edges` directly for behind-wavefront thin runs. Does a compact Rust `wfc_16` builder that writes Open's `edges[m]` and `inline16` spelling directly (dropping `records`, `Open::Pass1`, `image_order`, `induced`, and behind-wavefront `outq` traffic) beat Open's current `construct_first_slot8 + induced + wire_fwd_edges` on real Wikidata blocks, or do the `8.04M` partner splits and `2.86M` FIFO joins outweigh eliminating `Open::Pass1 + induced`?**

---

## 7. Reproduction

All standalone C++20 sources live in `research/synthesis/evolving-inverse-run-formation/` and depend only on `research/foundations/two-stacks/{data.hpp,stacks.hpp,stack_read.hpp}`:

```sh
d=$(mktemp -d)
# 1. Causal horizon obstruction (exhaustive n=4..12 + 180 primitive twins + 431 Wikidata blocks)
g++ -std=c++20 -O2 -g -fsanitize=address,undefined -fno-sanitize-recover=all \
    research/synthesis/evolving-inverse-run-formation/horizon_witness.cpp -o "$d/horizon_witness"
"$d/horizon_witness" --stream < wikidata.e

# 2. X-order 256-FIFO wavefront unit checks (51,611 ASan/UBSan checks + 13e405de escape)
g++ -std=c++20 -O2 -g -fsanitize=address,undefined -fno-sanitize-recover=all \
    research/synthesis/evolving-inverse-run-formation/verify_wavefront.cpp -o "$d/verify_wavefront"
"$d/verify_wavefront"

# 3. Three-way adversary separation (4-letter primitive quadratic X-order vs Two-Stacks)
g++ -std=c++20 -O2 -g -fsanitize=address,undefined -fno-sanitize-recover=all \
    research/synthesis/evolving-inverse-run-formation/xorder_adversary.cpp -o "$d/xorder_adversary"
"$d/xorder_adversary"

# 4. Full 431-block Wikidata byte-exactness for wavefront (t=0,1,4,8,16) & direct_twostack (t=0,16)
g++ -std=c++20 -O3 research/synthesis/evolving-inverse-run-formation/verify_wavefront.cpp -o "$d/wf"
g++ -std=c++20 -O3 research/synthesis/evolving-inverse-run-formation/direct_twostack.cpp -o "$d/dts"
bzip2 -dc wikidata.bz2 > "$d/plain"
for k in 0 1 4 8 16; do "$d/wf" --decode "$k" < wikidata.e > "$d/wf_$k.plain" && cmp "$d/plain" "$d/wf_$k.plain"; done
for k in 0 16; do "$d/dts" "$k" < wikidata.e > "$d/dts_$k.plain" && cmp "$d/plain" "$d/dts_$k.plain"; done
```
