export const meta = {
  name: 'pic-calib',
  description: 'Blind calibration of the synthesis price screen on known controls: a false positive (twin copies), a true positive (front ranks) and an over-budget constructor (ordered phrase column)',
  whenToUse: 'before any native build in paid-inversion-climb; rerun after any change to the screen rules',
  phases: [
    { title: 'Price', detail: 'blind first-principles pricing of each control body' },
    { title: 'Check', detail: 'blind independent reproduction' },
    { title: 'Review', detail: 'blind adversarial cost review' },
  ],
}

const INV = 'research/explorations/paid-inversion-climb'
const BOOK = (args && args.bookkeeping) || ''
const BLIND = [
  'You are an internal worker of the investigation explore--paid-inversion-climb (repository /home/user/mibz2; INV = research/explorations/paid-inversion-climb). One principal session holds the research lease; you are not a repository swarm peer. Never run frontier.py claim/renew/release/brief/arrive/depart; never push, open or edit PRs, dispatch workflows or request the i9; never change git refs or commit; write only the file your role names.',
  'Build-free: compile nothing (no cargo, rustc, lake), rebuild no corpus or capture; Python 3 with numpy only.',
  'BLIND PRICING: this is a calibration of the pricing procedure. Price the body from first principles. Do NOT read, grep or search any record of prior outcomes: not frontier/ (dead-ends.tsv, deltas, claims), docs/journal, docs/site, INV/map/, INV/LEDGER.md, INV/rounds/, INV/synth/W*/, research/explorations/ (except research/explorations/bulk-operation-synthesis code and research/explorations/synth-operation-holes/holes.py, which tools.py imports), research/composition-probes/, git log or PR text. Allowed inputs: INV/synth/README.md, INV/synth/tools.py (T.HOLES, T.hole, T.budget, T.possible, T.N, T.STAGE_MS, T.FLOORS, T.atlas()), INV/captures/ (load.py with 16 dev blocks of exact arrays: L, psi, walk, pos, text, thin, S, wlen, off, strips, syms; blocks.md; callgrind.md with the shipped kernels instruction and mispredict counts), INV/vocab/prices.md, research/cost-map/ (plan.py, results/*.json), research/lean-bwt/, and the shipped decoder source at /home/user/scratch/pic/base/src (read it to know what the shipped stages do).',
  'Objective units: x1 CPU ms over the 233 Open Wikidata blocks, route 10t_direct, release 0.5.35. Whole call 352.677 ms; bar 10.58 ms. Stage costs x1 ms: scan+huffman 41.586, mtf 32.537, pass1 34.534, arena 9.819, eliminate 32.666, seal 10.766, wire 13.312, chase 42.644, spell+check 127.829. x1 counts: n 209,697,662; syms 24,970,771; runs 16,320,934; m (tour visits) 26,567,581; strips 755,021; bands 827,858. A root budget is the most a body may cost IN TOTAL and still save the bar; lb_ms and est_ms are whole-body totals comparable with it.',
  'Evidence classes kept separate: PROVED, PRICED (counts times measured prices, derivation written; a lower bound only if every term is unavoidable), UNKNOWN. No intermediate is free: charge acquisition, construction, allocation, branches and mispredictions (3.65 ns each), instructions, memory traffic, downstream work, fallback, RLE1, CRC and first touch.',
  BOOK,
  'Write your file early as a skeleton and keep it current.',
].filter(Boolean).join('\n\n')

const CONTROLS = [
  { id: 'C1', sig: 'Links->Output', budget: 159.89,
    body: 'Chase the tour with the shipped twelve-lane chase, but skip visits whose output can be copied. At rank x, the strand on rank x-1 or x+1 spells the same text for as long as every step is a twin step: two adjacent ranks with the same word and consecutive links. The decoder can test that from its own links and codes, and it keeps the tour state, because the target rank is the source rank plus or minus one. Output of a copied stretch is copied from the twin strand earlier output instead of being chased and spelled.',
    facts: 'Exact census on all 233 blocks, twelve lanes, copy source already stepped by the lanes: 76.0% of link reads and 74.4% of spellings remain; 417,288 copies; 44,441,545 bytes copied (21.2%); 17,782,360 twin tests; of the 26.6M adjacent rank pairs, 16.5M break.' },
  { id: 'C2', sig: 'Strips+ThinQ<-Syms', root: 'Syms->Strips+ThinQ', budget: 56.49,
    body: 'The MTF/RLE2 front, which turns the Huffman-decoded symbols into the last column runs, writes Open Pass 1 outputs directly while it decodes: the per-byte queues of thin rows (ThinQ) and the strips (runs longer than 16, cut at the primary row). The separate Pass 1 pass over materialised run records disappears; the front keeps per-byte counters and queue cursors as it emits each run.',
    facts: 'Per-symbol and per-run counts from the captures; the shipped front and Pass 1 kernels are runs.rs front_avx2_u8 and open.rs construct_first_slot8 / process_chunk_slot8 (see captures/callgrind.md).' },
  { id: 'C3', sig: 'Runs->Strips+ThinQ', budget: 46.0,
    body: 'Before Pass 1, translate the last column to an ordered phrase column: choose monotone tiers g on bytes and suppress every row y with g(L[y]) < g(F[y]) (exact by the ordered-decoder theorem in research/lean-bwt), so Open retains 39.4% fewer rows (maximal runs 15.14M to 9.32M x1). The translation is a pass over the MTF/RLE2 run stream that must produce the translated runs (byte, length) Pass 1 consumes. Its budget is the translation constructor alone: at most 2.82 ns per original maximal run (46.0 ms x1 over 16.32M runs) for the whole change to clear the bar.',
    facts: 'Counts from the captures: runs per block, the fraction of rows with g(L) < g(F) for a tiering you choose, run splits and merges the translation causes.' },
]

const PRICE = { type: 'object', properties: { file: { type: 'string' }, lb_ms: { type: 'number' }, est_ms: { type: 'number' }, bookkeeping_ms: { type: 'number' }, items: { type: 'array', items: { type: 'object', properties: { what: { type: 'string' }, count_x1: { type: 'number' }, ns_each: { type: 'number' }, ms_x1: { type: 'number' }, cls: { type: 'string', enum: ['PROVED', 'PRICED', 'UNKNOWN'] } }, required: ['what', 'ms_x1', 'cls'] } }, verdict: { type: 'string', enum: ['promising', 'marginal', 'prune'] }, reason: { type: 'string' } }, required: ['file', 'lb_ms', 'est_ms', 'bookkeeping_ms', 'items', 'verdict', 'reason'] }

const results = await pipeline(CONTROLS,
  (c) => agent(BLIND + '\n\nROLE: pricing worker. Candidate body for root ' + (c.root || c.sig) + ' (budget ' + c.budget + ' ms x1):\n' + c.body + '\nFacts you may use: ' + c.facts + '\nPrice the whole body: every term, unavoidable terms only in lb_ms, an estimate in est_ms, and in bookkeeping_ms the part of the cost spent keeping the result exact (state the decoder must produce or consume that the shipped code does not). Itemise. Decide promising, marginal or prune against the budget. Write INV/synth/CAL/' + c.id + '-price.md.', { label: 'price:' + c.id, phase: 'Price', schema: PRICE }),
  (p, c) => agent(BLIND + '\n\nROLE: independent checker. A worker priced this body for root ' + (c.root || c.sig) + ' (budget ' + c.budget + ' ms x1):\n' + c.body + '\nFacts: ' + c.facts + '\nIts result: ' + JSON.stringify(p) + '\nReproduce or refute every term with your own counts and prices; add what it missed; give your own lb, est and bookkeeping. Write INV/synth/CAL/' + c.id + '-check.md.', { label: 'check:' + c.id, phase: 'Check', schema: PRICE }).then(v => ({ p, v })),
  (pv, c) => agent(BLIND + '\n\nROLE: adversarial cost reviewer. Body for root ' + (c.root || c.sig) + ' (budget ' + c.budget + ' ms x1):\n' + c.body + '\nFacts: ' + c.facts + '\nWorker: ' + JSON.stringify(pv.p) + '\nChecker: ' + JSON.stringify(pv.v) + '\nAttack the estimate: hidden or free intermediates, per-visit or per-run work done where no saving happens, scatters and probes and their working sets, data-dependent branches and lost memory-level parallelism, first touch, RLE1, CRC, fallback. Give your own lb, est and bookkeeping and a verdict. Write INV/synth/CAL/' + c.id + '-review.md.', { label: 'review:' + c.id, phase: 'Review', schema: PRICE }).then(r => ({ c, p: pv.p, v: pv.v, r }))
)
return results.filter(Boolean).map(x => ({ id: x.c.id, budget: x.c.budget,
  price: x.p && { lb: x.p.lb_ms, est: x.p.est_ms, book: x.p.bookkeeping_ms, verdict: x.p.verdict },
  check: x.v && { lb: x.v.lb_ms, est: x.v.est_ms, book: x.v.bookkeeping_ms, verdict: x.v.verdict },
  review: x.r && { lb: x.r.lb_ms, est: x.r.est_ms, book: x.r.bookkeeping_ms, verdict: x.r.verdict, reason: x.r.reason } }))
