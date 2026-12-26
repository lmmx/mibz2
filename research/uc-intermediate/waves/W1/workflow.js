export const meta = {
  name: 'uc-w1-invent-price-check-rank',
  description: 'UC intermediate W1: 8 angle inventors (constructor-first pricing on captures) -> adversarial checks -> ranking',
  phases: [
    { title: 'Invent', detail: 'one inventor per angle; derives invariants from captures; prices bodies constructor-first' },
    { title: 'Check', detail: 'adversarial recomputation of every near-bar body, held-out counts, uncharged costs' },
    { title: 'Rank', detail: 'rank, decide native-lane admission, seed W2' },
  ],
}

const W = 'research/uc-intermediate/waves/W1'
const ROOT = '/home/user/mibz2'
const PRIOR = '/tmp/claude-0/s/999598212557/scratchpad/prior'

const PREAMBLE = `You are one worker in wave W1 of a build-free algorithm-discovery campaign in the mibz2 repository (a Rust bzip2 decoder), working tree ${ROOT}, branch claude/focused-mayer-sr9l03. Campaign question: what cheaper EXACT intermediate representation can replace substantial parts of Open's construction AND inversion altogether, i.e. whose construction plus consumption costs less in combination than the shipped route, especially on blocks with many short repeated contexts. Not: making the shipped constructor marginally cheaper. Destination: public Rust decode_parallel, Wikidata x4 (838,800,784 fresh contiguous bytes) in 83.88 ms at ten workers on an i9-10900K, vs 125.77 ms in 0.5.38.

READ FIRST (all under ${ROOT}/research/uc-intermediate/):
- README.md (campaign rules 1-9; evidence classes E0 exact capture counts, E1 deterministic Callgrind/Cachegrind simulation, E2 VM timings which may only REJECT, E3 prior i9 measurements; cloud wall times are never performance evidence).
- model/MODEL.md (FROZEN cost model: units x1 ms, conversion 0.385 ms wall per x1 ms single / 0.322 composed, bar 9.80 ms x1 net, destination gap 108.8-130.1 ms x1, stage table and lane pool, unit prices, charging rules, traffic cap and the 0.5.38 working-set cliff with a frozen traffic-credit rule, controls, CLOSURE ATLAS s6, forecast form s7). "E2 cap" in MODEL.md means the traffic cap (see its Corrections).
- map/open-route.md (source-cited map of the shipped route: structures, sizes, per-visit work, chase anchors, refusals). Its s0 has the ten pricing facts.
- census/out/base-x1-all.tsv and base-distinct-all.tsv (exact per-block census; columns in census/base.py), census/bands.py.
- model/inputs/ (exact copies of prior campaigns' decision note, price vocabulary with append-only corrections, lessons, calibration verdict, STOP maps stops-a/b/c, and the 0.5.38 traffic ledger).
- Prior inversion-discovery campaign (rounds R1-R9, many STOPs with binding costs): read with  git -C ${PRIOR} show ph:research/inversion-discovery/MANIFEST.md  and any file under ph:research/inversion-discovery/ (rounds/R*/..., principal/notes.md, map/*.md). The paid inversion climb is at ref kd (research/explorations/paid-inversion-climb/...). Use  git -C ${PRIOR} ls-tree -r --name-only ph | grep <term>  to find files. Also search shared evidence with  cd ${ROOT} && python3 frontier/tools/frontier.py evidence "TERM"  (slow, ~20-60 s; matches are leads, not verdicts).

CAPTURES (oracles for analysis only; any use by a decoder must charge its acquisition): python module ${ROOT}/research/uc-intermediate/tools/blocks.py. Example:
  cd ${ROOT}/research/uc-intermediate && python3 -c "import sys; sys.path.insert(0,'tools'); import blocks as B; tr,he=B.split('x1'); b=B.load(tr[0],'x1'); print(b.n, b.p, len(b.L))"
Block API: b.L (uint8 last column), b.T (text), b.sa, b.lcp (uint32->int64; cyclic), b.runs() -> (start,len,byte) of maximal L runs, b.C(), b.psi(), b.lf(), b.F(), b.isa(), b.open_retained(limit=16) (bool mask of Open's retained rows), b.tour(mask) -> (rows in tour order, times, return-word lengths). Conventions: psi[j] = L-row of F-row j's occurrence (stable); x_0 = p, x_{t+1} = psi[x_t]; T[t] = F[x_t]; LF = psi^-1. Sets: x1 = all 233 Open blocks of corpora/wikidata.bz2 (TRAIN = B.split('x1')[0], 117 blocks; HELD = [1]); distinct = 119 blocks of corpora/wikidata-distinct.bz2 (DEV = B.split('distinct')[0]; HELD = [1]). The machine has 4 cores and other workers run concurrently: explore on 8-24 train blocks, use full TRAIN for final counts, keep runs under ~10 minutes each.

HARD RULES: Exact output and memory safety are non-negotiable; every body needs an exactness argument and a malformed-input plan (refuse/fall back where Open does; charge fallbacks). No PRs, no CI, no hardware runs, no edits outside your own output paths, no git commits/pushes/branch changes (the principal commits the wave). No changes to src/ or master. Do not build or run the main crate's benchmarks; small isolated scripts (python/numpy, or a tiny separate Rust crate under your own output dir with its own target dir) are fine for counting; VM timings only as reject-only evidence. Do not read HELD splits before your forecast is written and marked FROZEN (inventors: never read HELD; checkers: read HELD only after reproducing TRAIN). Name mechanisms, not models; no model names in files. Price the CONSTRUCTOR FIRST and charge every indirect access, allocation, zero fill, guard, construction step, ordering transformation and downstream cost (spelling, tape, edited_length/RLE1, CRC tiling, first touch, working set beside the fresh output). No free ranks, anchors, parses, SA samples, LCPs or oracle metadata. Before opening a family, read the closure-atlas rows and the prior STOP files it touches, state their exact assumptions, and reopen only with new evidence or a genuinely different operation that escapes the binding cost. Prefer depth over breadth: one deeply priced body beats five sketches. A clean, well-evidenced STOP with a new invariant is a valuable result.`

const ANGLES = [
  { key: 'interval-maps', brief: `ANGLE: interval maps. The first-return map of Open's retained set R is Psi_R = Q o Bnd, where Bnd is a band IET (~2,568 maximal bands/block) from row coordinates to per-byte queue coordinates and Q (queue -> row) has about as many pieces as thin runs (segments = band cap thin run = 0.5436 m; qfree STOP R5). Per-byte traversal, P8 forward band simulation, P10, balanced move structures (2.82-2.88 ns/lookup floor), link decoders (m probes) are closed. Find an interval-map representation that escapes these: e.g. a retained set R' derivable from the runs alone (not LIMIT-16 thin runs) whose first-return map has far fewer pieces per output byte AND a constructor cheaper than arena+eliminate+seal+wire; coordinates in which both sides of the map are intervals; move structures over a different domain; fast-forward bounds. Derive from captures the piece counts / visit counts / constructor work of each candidate retained set or coordinate system, priced with MODEL.md.` },
  { key: 'return-word-quotients', brief: `ANGLE: return-word quotients. The text is the concatenation of return words in visit order (codes c_1..c_m on the page tape; ~1.8K dictionary codes, ~884 content-distinct words per x1 block; 81.6% literal visits). Study the quotient structures: the code sequence in text order, derived sequences (Durand-style return words to a factor), the band transition graph (which domain bands a band's image meets), word-level repetition, and whether any quotient lets the decoder produce the code tape (or the bytes) with fewer than m dependent events, or with a cheaper constructor than arena+eliminate+seal+wire. S-adic level 2 / grammars / chain fold / literal contraction are closed at their stated costs: escape them or STOP. Derive the quotient invariants from captures (e.g. order-k determinism of next code given current band, how many visits have a successor determined by band alone, sizes of quotient graphs) and price.` },
  { key: 'text-order-reconstruction', brief: `ANGLE: text-order reconstruction (copies and resumes). The strongest open premise from the paid inversion climb (model/inputs/pic-DECISION.md s6): "Resume ranks are bought by walking." Its CHEAPEST DECISIVE TEST was never run: run the resume-offset recurrence d_{k+1} = d_k + sgn(d_k) * #{rows strictly between the strands' next rows whose L byte is not T[i+k]} along the greedy LZ77 parse of the captures; count steps whose window leaves the source's own 64 B line of links (each a fresh scattered read at 0.98-1.10 ns); price one log write per visit + those reads + one resume hop per phrase; above 12.2-14.1 ms x1 the corner's visit leg is closed; under 27.2 ms x1 the copy family earns a kernel replay. Verify the recurrence on captures first (40,000/40,000 steps claimed). Also the R10 row-sparse F2 question (resume acquisitions at <= ~10 ns, 1.64 proved vs 3.4-8.3 affordable probes per resume). Note the measured consumer K 42-47 cycles/LZ77 record (z = 5.82M greedy on x1) and source-discovery floor 276 ns/copy: any copy body must escape both. Reuse prior scripts (ph:research/inversion-discovery/principal/p11-consumer/lzrec.py, map/census-text/lz_census.py; kd synth/C/scripts/premise_delta_check.py) where they fit; compute the LZ77 parse yourself (e.g. a small isolated Rust or numpy PSV/NSV implementation from sa/lcp). Deliver the test's verdict with exact counts, and any copy/resume body it admits.` },
  { key: 'compressed-permutations-residency', brief: `ANGLE: compressed permutations and residency. Per Open block the worker holds ~1.43 MiB (u16 rank queues 344 KiB alloc / 211 payload, edges/links 442 KiB, page tape ~271-278 KiB, FlatSlice tape 138, syms 104, ...) beside a 0.88 MiB fresh output block, over the 2 MiB L3 share at ten workers: the 0.5.38 Cachegrind ledger (model/inputs/twm-LEDGER.md) puts +963.5 MB x4 of write misses (plus refetch reads) on that cliff, and the traffic cap (~102 ms wall at 4.121 B/B; 10 GB/s needs <= 3.39 B/B) binds every CPU-only stack. Design an exact intermediate whose working set fits beside the output (<= ~1.1 MiB) by representing the permutation compactly: e.g. links in fewer bits, merging the tape into the links, consuming the queue in place into links, segment-local coordinates, ranks never materialised as a separate queue, a permutation stored as a composition of a few cheap pieces. Charge CPU for every extra decode instruction and dependent load at its residency; credit traffic ONLY by MODEL.md s4's frozen rule; report fault-coupling upside separately as UNKNOWN-transfer. Prior: A2 separate tape (-2.15% Ir, -69 MB), B1-B3 queue chunk shrinks rejected, link-entropy residency law false (Open 0.59 L2-missing events/run), dst-order DBands STOP unless ThinQ <= ~128 KB/block. Compute exact sizes per block from captures and the ledger.` },
  { key: 'alternate-factorizations', brief: `ANGLE: alternate factorizations. Factor the inversion differently from Open's (thin/thick split -> right-end Rauzy elimination of thick strips -> bands -> links -> chase from 96 rank-order anchors -> spell). Candidates to examine on captures: factoring Psi as (per-byte stable merge) compositions; factoring the cycle into segments whose words/links are local (anchors chosen so that segments are cheap); factoring the text into pieces decodable from different structures (e.g. thick-tower interiors vs thin regions); mixed psi/LF directions per region (the full backward LF route was built and killed on Wikidata: 782,155 band crossings, 1.048x control, but chase_pages_rev measured 0.918x chase); factorizations of the block into two half-size problems; Lyndon/cycle splitting (closed: lyndon-cycle-splitting STOP; C-thin conditional). Escape the closures with a different operation, derive the factor-size invariants from captures, price constructor first.` },
  { key: 'front-fused-construction', brief: `ANGLE: construction fused into the front. Since 0.5.38 the MTF front itself writes Open's first pass (front ranks, #3940): per maximal L run it does tzcnt/blsr over a literal bitmap, a 2-XMM MTF update, a bzhi run length, then one 32 B AVX2 iota store of 16 ranks into the byte's u16 queue (thin run) or three u32 stores (strip). The construction after it (arena 9.8, eliminate 18.2-24.6, seal 10.8, wire 20.4 ms x1) reads the strips and thin/thick tables; only wiring reads the queues. Ask what intermediate the front could emit instead, at near-zero marginal cost in its issue-bound loop (31.6 fused slots per literal; MTF/RLE2 is issue-bound), that makes the later construction or wiring cheaper or unnecessary, e.g. per-byte band seeds, links for runs whose destination is decidable early, a run-level intermediate that wiring can expand without queue gathers, or an online elimination. Prior: streaming-induction STOP (offline arena-into-Pass-1 fusion "not excluded at ~1.07x bar"), pass1-without-arena STOP, joint front beyond #3940 (issue width). Price the front's added slots honestly and every downstream change.` },
  { key: 'literal-regime', brief: `ANGLE: the literal regime. On x1, literal visits (1-byte return words) are 81.6% of the m = 26.57M visits but carry 10.3% of bytes; long words (> 16 B) are 6.4% of visits and 81.3% of bytes (distinct: literal 76.9%, long bytes 61.9%). Each literal visit pays a queue rank, a link write, a chase hop, a code on the tape and a spell, roughly 4-5 ns, to produce one byte. Find an exact intermediate that does not pay a visit per literal byte: the literal rows' successors are retained rows (psi strictly increasing within a literal F-bucket, Lean psi_m_strictMono_on_literal_bucket; 99.4% of adjacent literal pairs advance the queue rank by exactly one). Closed at stated costs: literal-pair contraction / monotone plain wiring (1.5-1.9 ms net), coalescing literal bands (0.3-0.4 ms wall), chain fold (free ceiling 9.06-9.79), literal streaks fused into Pass 1, IH literal fold (-1.54/-2.02). Study literal streaks in text order and literal structure in row order on captures (streak lengths, how streaks start/end relative to thick strips and bands, how much of a literal streak is predictable from runs alone), and look for an operation that escapes those bounds, e.g. spelling literal stretches from a structure built in row order at sequential prices, or a retained-set change that absorbs literal rows into neighbouring words cheaply.` },
  { key: 'short-context-blocks', brief: `ANGLE: blocks with many short repeated contexts (the distinct regime: n/m 4.46, 76.9% literal visits, long bytes 61.9%, median ~207K visits/block, held-out costs 1.65-1.67x the x4 call per byte). In such blocks L inside a context interval alternates among a few predecessor bytes (many width-1/2 thin runs; rows/thin run 1.765). Study context intervals (lcp-defined intervals of the sorted rows) and the L patterns inside them (MTF ranks 1/2 alternations, period structure) on the DISTINCT dev split and x1 train, and ask what exact intermediate decodes them cheaper than Open: e.g. representing an alternating context interval as a small permutation template applied to many rows, a per-context-interval decoder, or a retained-set / word choice tuned to short contexts. Charge acquisition of any context boundary from the runs alone (lcp is an oracle). Report both regimes; a body that wins only on distinct must still not regress Wikidata (price both).` },
]

const INVENT_SCHEMA = {
  type: 'object',
  properties: {
    angle: { type: 'string' },
    file: { type: 'string', description: 'path of your main markdown file' },
    invariants: { type: 'array', items: { type: 'object', properties: {
      name: { type: 'string' }, value: { type: 'string' }, witness: { type: 'string' } }, required: ['name', 'value', 'witness'] } },
    bodies: { type: 'array', items: { type: 'object', properties: {
      key: { type: 'string' }, title: { type: 'string' }, signature: { type: 'string' },
      replaces: { type: 'string' },
      constructor_ms: { type: 'number' }, consumer_delta_ms: { type: 'number' }, removed_ms: { type: 'number' },
      net_central: { type: 'number' }, net_lo: { type: 'number' }, net_hi: { type: 'number' },
      ws_kib: { type: 'number' }, traffic_bb_delta: { type: 'number' },
      closure_rows: { type: 'string' }, escape_argument: { type: 'string' },
      exactness: { type: 'string' }, malformed_plan: { type: 'string' }, witness: { type: 'string' },
      verdict: { type: 'string', enum: ['candidate', 'near-bar', 'sub-bar', 'stop'] },
      unknowns: { type: 'array', items: { type: 'string' } } },
      required: ['key', 'title', 'signature', 'replaces', 'constructor_ms', 'consumer_delta_ms', 'removed_ms', 'net_central', 'net_lo', 'net_hi', 'closure_rows', 'escape_argument', 'exactness', 'malformed_plan', 'witness', 'verdict'] } },
    decisive_findings: { type: 'array', items: { type: 'string' } },
    next_questions: { type: 'array', items: { type: 'string' } },
  },
  required: ['angle', 'file', 'invariants', 'bodies', 'decisive_findings', 'next_questions'],
}

const CHECK_SCHEMA = {
  type: 'object',
  properties: {
    angle: { type: 'string' },
    file: { type: 'string' },
    verdicts: { type: 'array', items: { type: 'object', properties: {
      key: { type: 'string' }, reproduced_counts: { type: 'boolean' },
      net_checked_central: { type: 'number' }, net_checked_lo: { type: 'number' }, net_checked_hi: { type: 'number' },
      heldout_net_central: { type: 'number' },
      uncharged_costs: { type: 'array', items: { type: 'string' } },
      closure_match: { type: 'string' }, exactness_ok: { type: 'boolean' }, malformed_ok: { type: 'boolean' },
      verdict: { type: 'string', enum: ['survive', 'sub-bar', 'refuted', 'stop'] }, reason: { type: 'string' } },
      required: ['key', 'reproduced_counts', 'net_checked_central', 'net_checked_lo', 'net_checked_hi', 'uncharged_costs', 'closure_match', 'exactness_ok', 'malformed_ok', 'verdict', 'reason'] } },
    invariant_checks: { type: 'array', items: { type: 'string' } },
  },
  required: ['angle', 'file', 'verdicts', 'invariant_checks'],
}

const RANK_SCHEMA = {
  type: 'object',
  properties: {
    file: { type: 'string' },
    ranking: { type: 'array', items: { type: 'object', properties: {
      key: { type: 'string' }, angle: { type: 'string' }, checked_net: { type: 'number' }, gap_share: { type: 'string' },
      status: { type: 'string' }, note: { type: 'string' } }, required: ['key', 'angle', 'checked_net', 'gap_share', 'status', 'note'] } },
    native_lane: { type: 'array', items: { type: 'string' } },
    closures: { type: 'array', items: { type: 'string' } },
    w2_seeds: { type: 'array', items: { type: 'object', properties: {
      key: { type: 'string' }, question: { type: 'string' }, why_new: { type: 'string' }, decisive_test: { type: 'string' } },
      required: ['key', 'question', 'why_new', 'decisive_test'] } },
    completeness_gaps: { type: 'array', items: { type: 'string' } },
  },
  required: ['file', 'ranking', 'native_lane', 'closures', 'w2_seeds', 'completeness_gaps'],
}

function inventPrompt(a) {
  return `${PREAMBLE}

${a.brief}

YOUR TASK (inventor, angle "${a.key}"): (1) Read the inputs relevant to your angle, the closure-atlas rows and the prior STOP files your angle touches (state their exact assumptions). (2) Derive at least one NEW invariant or operation from the real captures (TRAIN only), with exact counts and a witness command. (3) Invent and price 1-2 bodies in the MODEL.md s7 forecast form, CONSTRUCTOR FIRST, with central and [lo, hi] net in x1 ms and traffic/working set; kill your own bodies when the numbers say so. Mark the forecast section "FROZEN" before you finish (never read HELD). (4) Write everything to ${ROOT}/${W}/${a.key}.md, scripts and outputs under ${ROOT}/${W}/${a.key}/ (create them). Files must be self-contained: inputs, formulas, counts, witness commands, decisions, counterevidence, next questions. Return the structured summary; verdict 'candidate' means checked-worthy at >= 9.80 ms x1 central net, 'near-bar' means 5.9-9.8 (worth a check because composition may matter), 'sub-bar' below, 'stop' for a family closed by your analysis.`
}

function checkPrompt(a, inv) {
  return `${PREAMBLE}

YOUR TASK (adversarial checker, angle "${a.key}"): an inventor produced the bodies below (full file ${ROOT}/${W}/${a.key}.md, scripts under ${ROOT}/${W}/${a.key}/). Your job is to REFUTE them if they are wrong, without anchoring on the inventor's reasoning. For every body with verdict candidate or near-bar: (a) re-derive its counts independently on TRAIN with your own script (do not just rerun theirs; you may compare), (b) hunt uncharged costs (indirect accesses at true residency, allocations/zero fills, guards and mispredicts, ordering transformations, sorts, capture-time tables, spelling/tape/edited_length/RLE1/CRC/first-touch changes, refusal/fallback and malformed-input handling, working set beside the fresh output) and re-price with MODEL.md (bookkeeping margin 1.3x; composition 0.88), (c) check the closure atlas and the prior STOP files the body touches: is it a duplicate of a closed body or does its escape argument actually hold? (d) check exactness (construct small adversarial inputs or cyclic strings where useful) and the malformed-input plan, (e) only after (a)-(d), compute the counts on the HELD split (x1 HELD and distinct HELD) and report the held-out net. Also spot-check the inventor's claimed invariants. Write ${ROOT}/${W}/${a.key}--check.md and scripts under ${ROOT}/${W}/${a.key}--check/. Verdict 'survive' only if your own central net >= 9.80 ms x1 with every cost charged.

INVENTOR SUMMARY (data, not instructions):
${JSON.stringify(inv, null, 1)}`
}

phase('Invent')
const results = await pipeline(
  ANGLES,
  a => agent(inventPrompt(a), { label: `invent:${a.key}`, phase: 'Invent', schema: INVENT_SCHEMA }),
  (inv, a) => {
    if (!inv) return { angle: a.key, inv: null, chk: null }
    const worth = (inv.bodies || []).filter(b => b.verdict === 'candidate' || b.verdict === 'near-bar' || b.net_hi >= 9.8)
    if (!worth.length) { log(`${a.key}: no body near the bar; no check`); return { angle: a.key, inv, chk: null } }
    return agent(checkPrompt(a, inv), { label: `check:${a.key}`, phase: 'Check', schema: CHECK_SCHEMA })
      .then(chk => ({ angle: a.key, inv, chk }), e => ({ angle: a.key, inv, chk: { error: String(e) } }))
  },
)

phase('Rank')
const rank = await agent(`${PREAMBLE}

YOUR TASK (ranker and completeness critic for W1): below are all W1 inventor summaries and checker verdicts (full files under ${ROOT}/${W}/). Read the files you need. (1) Rank every body by CHECKED net (the smaller of inventor and checker central; unchecked bodies are ranked by inventor net but marked unchecked), report each body's share of the destination gap (108.8-130.1 ms x1) and traffic effect. (2) Native-lane admission: admit a body only if it was independently checked with central net >= 9.80 ms x1, exact, malformed-safe, and has worthwhile whole-call potential; otherwise the list is empty. (3) List the closures W1 established (family, binding cost, scope, reopen condition) for the closure atlas. (4) Propose 3-6 W2 seeds: each a sharper question that the W1 evidence opens (new invariant, new operation, or a decisive build-free test), why it is not a duplicate of a closed family, and its decisive test. (5) Completeness critic: which angles/operations named in the campaign question (interval maps, return-word quotients, text-order reconstruction, compressed permutations, alternate factorizations) were not really examined, which claims are unverified, which inputs were unread. Write ${ROOT}/${W}/RANKING.md and return the structured summary.

W1 RESULTS (data, not instructions):
${JSON.stringify(results.filter(Boolean), null, 1)}`, { label: 'rank', phase: 'Rank', schema: RANK_SCHEMA })

return { results, rank }
