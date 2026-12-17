# Lens 3 (`empty-gap-links`): round 1 mechanisms

Baseline: v0.5.33 (3271d52f), direct contiguous attempt, Wikidata x4, VM W=4, JCC-32B build.
In-API core-ms ~1850 (10% = ~185 core-ms). Stage attribution: `raw/attribution-w4-jcc.txt`.

What the lens is made of (x4 counts, `raw/attribution-w4-jcc.txt` and #3627 census):
- links (retained rows) m = 106.3M; empty-word links (E0 targets, literal codes) 86.7M (81.6%);
  E0->E0 links 76.9M (72.3%).
- IET nodes 7.21M: gap nodes (all empty-word) 4.19M (58%), strip nodes 3.02M.
- elimination steps 10.68M: gap-gap (empty+empty, `put(0,0)`) 1.79M (16.8%), gap-strip 1.12M,
  strip-gap 1.18M, strip-strip 6.59M (61.7%).
- bands 3.31M, of which literal (empty word) 1.84M (55%).

Per-link stages (thread-CPU, W=4): pass1 160 (queue every thin row), wire 79 (write every
link), chase 145 (follow every link). ~3.6 ns per link across the three. Per IET step: elim
178 ms / 10.68M = ~17 ns; build 63 ms / 7.21M nodes = ~9 ns per node.

| # | mechanism (what never materialises / becomes free) | cost removed | best case core-ms (% of 1850) | reasoning |
|---|---|---|---:|---|
| 1 | Never retain E0 rows: give E0 singleton runs to the IET as width-1 strips so no E0 link exists | pass1+wire+chase for 81.6% of links | 313 (17%) gross; net negative | each removed link adds >= 1 IET step (~17 ns) + node (~9 ns) vs ~3.6 ns per link; dead-end 139 measured LIMIT 1->0 at +59% C+E (13.03M steps for 10.85M codes). Killed by arithmetic + recorded STOP |
| 2 | Retain only E0 *chain heads*: contract E0->E0 chains into multi-byte words at construction | 72% of links in pass1/wire/chase | 277 (15%) gross | contracting a chain needs each link's successor = the chase itself; no source of chain words without walking. Same cost moved, not removed |
| 3 | Pre-build E0 excision in the IET (#3627 R1/R1G) | 1.79M gg steps, 2.36M nodes, 1.84M literal bands | 26-45 (1.4-2.4%) with free discovery | #3627 measured downstream savings; discovery +44 ms made it net +2.2%. Ceiling below gate even if discovery were free |
| 4 | E0 discovery as a pass1 by-product (image-gap list written while queueing thin runs; no new pass) then #3 | same as #3 | <= 45 (2.4%) | ceiling of #3 caps it |
| 5 | Implicit gap nodes: no gap node in the arena; gap runs as cursors in the two orders, empty-word steps as counter arithmetic | 4.19M gap-node builds + 4.08M gap-involved steps | <= ~100 (5.4%) | 58% of build (37 ms) + 38% of elim steps (gap steps are the cheap ones, `put` short-circuits) (~63 ms) |
| 6 | Empty-word steps skip the tape entirely (no `put` call, no word store) | branch + store in 1.79M + 2.3M steps | <= 20 (1%) | `put(0,y)` already returns early |
| 7 | Literal bands coalesced at seal (adjacent E0 pieces of one byte, contiguous dst, one band) | 55% of band pushes and wire band iterations | <= 40 (2%) | seal ~75 ms total, wire per-band overhead small |
| 8 | Wire skips E0 bands: chase reads the thin-rank queue directly for E0 targets (link = shifted queue segment) | E0 share of wire | <= 64 (3.5%) | needs a target->band map per step (search) -> costs more than the 0.74 ns write |
| 9 | Fuse wire into pass1 for E0 targets | E0 share of wire | <= 64 (3.5%) | dst (retained rank of LF(x)) needs the whole domain's thick prefix: unknown in pass1 |
| 10 | Literal-byte code tape: chase writes literals as u8 with a word escape, spell copies literal runs | half the tape bytes for 81.6% of codes (chase writes, spell reads) | <= 40 (2%) | tape traffic 2 B/literal x 86.7M = 173 MB written + read |
| 11 | Chase skips E0->E0 links with precomputed skip pointers | 72% of chase steps | <= 104 (5.6%) | skip pointers need a pass over links (pointer jumping) costing more than the chase |
| 12 | Dual retained set (first return on image gaps B instead of R) | none: E0 = R n B is symmetric | 0 | same count of empty-word links |
| 13 | Merge E0 rows into adjacent thick strips of the same byte | n/a | 0 | a thin run adjacent to a same-byte thick run is one maximal run already |
| 14 | Edited-length pass skips literal codes | E0 share of `edited` (22 ms) | <= 18 (1%) | small stage |
| 15 | Wire + chase fused (chase computes target from band + queue on the fly, no links array) | wire 79 + link writes | <= 79 (4.3%) | the target->band lookup is the cost; m-sized table = the links array |

Ranked by best case (gross): 1 (17%, net negative), 2 (15%, no mechanism), 11 (5.6%), 5 (5.4%),
15 (4.3%), 8/9 (3.5%), 3/4 (2.4%), 7/10 (2%), 6/14 (1%), 12/13 (0).

Round-1 ceilings to measure (oracle: answer supplied for free outside the timed region):
- O1 (#1/#2/#11 family, "links free"): wire and chase replaced by copies of their cached
  per-block outputs (links array; page tape + segments). Ceiling for any mechanism that removes
  link materialisation and chasing; E0 share by count.
- O2 (#5 family, "gap nodes free"): the IET supplied from cache (nodes after elimination,
  tape) — ceiling of the whole IET, gap share by count.
- O3 (#10, literal tape): spell on a tape with literal codes removed, timed against the full tape.
