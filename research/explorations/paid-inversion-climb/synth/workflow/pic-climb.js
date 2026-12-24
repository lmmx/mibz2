export const meta = {
  name: 'pic-climb',
  description: 'Asynchronous Invent -> Check -> Rank climb for cheaper exact bzip2 inversion: distinct build-free inventors start from the map and seeds at once, every candidate gets its own adversarial check, checked survivors seed further invention, each result is checkpointed as it arrives',
  whenToUse: 'paid-inversion-climb continuous synthesis; resume with args.state rebuilt from synth/pool.jsonl and synth/queue.json',
  phases: [
    { title: 'Invent', detail: 'build-free inventors: map cells, seed picks, principal feed drops and refinements of checked survivors' },
    { title: 'Check', detail: 'one independent adversarial check per candidate' },
    { title: 'Feed', detail: 'ingest seed files and principal feed drops as they land' },
    { title: 'Checkpoint', detail: 'pool, ranking, ledger, dev-branch push, verified fetch' },
  ],
}

const A = args || {}
const INV = 'research/explorations/paid-inversion-climb'
const S = A.state || {}
S.roots = S.roots || []; S.pool = S.pool || {}; S.queue = S.queue || []; S.pruned = S.pruned || []
S.ingested = S.ingested || []; S.checkpoints = S.checkpoints || []; S.effort = S.effort || { tasks: 0, inventors: 0, checkers: 0, feeds: 0 }
S.seq = S.seq || 0
const BAR = 10.58
const LANES = Math.min(A.lanes || 5, 6)
const MAXT = A.max_tasks || 120
const CK_EVERY = A.ck_every || 4
const BRANCH = 'claude/kind-davinci-g6kqat'
const TAG = A.tag || ''
const SFX = TAG ? '-' + TAG : ''
const IDP = TAG || 'c'
const OTHER = TAG ? '\nOther climb instance: read ' + INV + '/synth/RANK.md before inventing and do not duplicate its candidates.' : ''

function cut(s, k) { s = String(s == null ? '' : s); return s.length > k ? s.slice(0, k) + '...' : s }
function normKey(k) { return String(k || '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 60) }
function hashStr(s) { let h = 0x811c9dc5; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 0x01000193) >>> 0 } return h >>> 0 }
function hex(h) { return h.toString(16).padStart(8, '0') }
function ascii(s) { return s.replace(/[^\x00-\x7e]/g, c => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0')) }
function num(x, d) { return (typeof x === 'number' && isFinite(x)) ? x : d }
const COMMIT = (pat, msg) => 'flock /home/user/scratch/pic/git.lock -c \'cd /home/user/mibz2 && git add -- ' + pat + ' && git -c user.name="Louis Maddox" -c user.email="louismmx@gmail.com" commit -q -m "' + msg + '" -- ' + pat + '\' (if git says nothing to commit, continue)'

const PRIORS = [
  { slug: 'iet-dynamics', desc: 'LF and psi as interval exchanges on L-runs: Rauzy-Veech induction, first returns, Kakutani towers, induced maps, return-time functions' },
  { slug: 'words-repetitions', desc: 'combinatorics on words: LZ77/LZ-End parses, maximal repeats, runs, left/right maximality exposed by L-runs; phrase copies and their exit states' },
  { slug: 'succinct-rank', desc: 'rank/select, sampling, the toehold lemma, wavelet structures; positions and ranks by counting from per-byte counts Pass 1 already has' },
  { slug: 'perm-cycles', desc: 'permutation algebra: cycle structure, conjugation, cycle leaders, pointer jumping and list ranking, splitting the single cycle into independently walkable segments' },
  { slug: 'grammar-slp', desc: 'grammar compression and straight-line programs, induced sorting run backwards, DAG-compressed words, sharing word structure across visits' },
  { slug: 'order-monotone', desc: 'order theory: monotone maps on context intervals, merge-path, sorted transport, descent decompositions' },
  { slug: 'simd-streaming', desc: 'data-parallel and streaming algorithms: prefix sums, segmented scans, scatter/gather, bit-parallelism, branch-free formulations (a mispredict costs 3.65 ns)' },
  { slug: 'memory-locality', desc: 'memory hierarchy: blocking, radix partitioning, cache-oblivious layouts, first touch and pages, memory-level parallelism' },
  { slug: 'automata-context', desc: 'automata and context models: the BWT as a context tree, De Bruijn graphs, finite-state transducers, deterministic local elimination rules' },
  { slug: 'algebraic-linear', desc: 'algebra: monoid homomorphisms and parallel prefix over composition, CRC linearity over GF(2), affine transport, associative reductions' },
  { slug: 'statistics-data', desc: 'data-driven structure of Wikidata JSON (literal visits, identifier streaks, LONG words), frequency-specialised paths, speculate-and-verify with a paid fallback' },
  { slug: 'graph-contraction', desc: 'graph algorithms: list and tree contraction, random-mate, independent-set contraction, Euler-tour techniques on the tour graph' },
  { slug: 'fusion-representation', desc: 'compiler view: fusing adjacent stages, removing materialised intermediates, changing representation width, moving work to where it is cheaper' },
  { slug: 'format-invariants', desc: 'bzip2 format knowledge: what MTF/RLE2/Huffman symbols reveal about L-runs and the BWT, encoder guarantees, cross-stage reuse' },
  { slug: 'counting-placement', desc: 'counting and placement: positions by counting rather than walking, prefix counts, deferred placement, count-then-place' },
  { slug: 'speculation-repair', desc: 'dataflow and speculation: speculative parallel walks with cheap repair, anchors and stitching, pipelining across blocks and workers' },
]

const CELLS = [
  { id: 'huffman', area: 'the Huffman front: RawRuns->Syms (budget 31.01 ms x1; scan+huffman 41.586)', hint: 'decode representations other than one symbol per table probe: selector-group-aware multi-symbol tables, run-token decoding of RUNA/RUNB sequences, canonical-code arithmetic, decoding two groups or two blocks in lockstep; check the front STOPs (L84 two-lane Huffman and the saturated-front rows) first.' },
  { id: 'mtf', area: 'inverse MTF/RLE2: Syms->Runs (21.96; mtf 32.537)', hint: 'representations of the recency list or of the symbol stream that make inverse MTF cheaper than one list update a symbol: deferred byte resolution, chunked permutation products, rank-space consumption by Pass 1, SIMD recency vectors; #3940 holds MTF->Pass 1.' },
  { id: 'front-joint', area: 'the joint front: RawRuns->Runs (63.54), Syms->Strips+ThinQ (56.49)', hint: 'joint Huffman+MTF+RLE2 representations that emit runs (byte, length) or Pass-1 records with less work than the two stages; price against #3940 and do not duplicate it.' },
  { id: 'induction', area: 'induction compute: Strips->Induced (31.9), Arena->Induced (22.09)', hint: 'eliminate runs at IPC 2.37 with 11.8 ms x1 of mispredicts; two-block AMAC interleaving (literature ceiling 13.3), branchless join, batched or sorted elimination orders, exact strip-tower pre-contraction (theory C3).' },
  { id: 'bands', area: 'band construction: Strips->Bands (42.67), Arena->Bands (32.85)', hint: 'a construction without data-dependent cuts (the open item in #4010): merge or sort based band derivation from strip images, interval-arithmetic batches; nested composition ran 1.97x.' },
  { id: 'wiring', area: 'wiring: Bands+ThinQ->Links (2.73), Induced+ThinQ->Links (13.5), Arena+ThinQ->Links (46.16)', hint: 'the direct route runs scalar AA-collecting wiring (map/code.md); wire_band is 8.65 ns with 42% bad speculation; new link or queue layouts.' },
  { id: 'spelling', area: 'spelling: Tour->Output (117.25; 55.97 after floors)', hint: 'spelling carries 15.27 ms x1 of mispredicts; the LONG branch, code classes, FSST-style tables, SIMD literal windows (theory-data C2 is below the bar): find a representation of the tour or dictionary that removes control flow, not bytes.' },
  { id: 'cross-block', area: 'cross-block reuse across consecutive blocks', hint: 'XB-SLP: 91.16% of join rules repeat across consecutive blocks, 0.9540x the whole decoder at 1W, 0.9789x at 4W, capped by +564-896 KiB a worker; cross-block dictionaries (80% single-use bytes); schedules that keep consecutive blocks on one worker; read-only shared structures within the per-worker working-set invariant.' },
  { id: 'output-memory', area: 'output memory behaviour at ten workers', hint: 'first touch on the critical path is 12.5 ms wall at ten workers; spelling sits at the DRAM write price; NT stores, helper prefault, per-block MADV_POPULATE_WRITE and MADV_HUGEPAGE are STOPs. Look for an exact mechanism the STOPs do not cover: the order of Plan and Finish jobs, which work overlaps which, or DRAM traffic per output byte.' },
  { id: 'identifiers', area: 'identifier streaks (42.59% of m on x1: GUIDs and SHA-1 hex, 68% in L runs of length 1)', hint: 'an exact representation that makes random-identifier visits cheaper than one hop a byte (literal-chain contraction needs a constructor <= 0.34 ns/m; alphabet-DAG STOP); exploit the 16-symbol alphabet, F-bucket structure, or the repeat structure of SHA-1 reference hashes.' },
  { id: 'composition', area: 'whole-call composition and the critical path at ten workers', hint: 'which set of holes could reach a 135-161 ms x1 cut, with sub-additivity (alpha 0.164; the 0.5.35 stack measured ~38%); which stages are on the critical path versus hidden behind memory; is 10 GB/s reachable at all on this route, and what is the minimum set of new operations it requires.' },
  { id: 'distinct', area: 'the held-out regime (distinct blocks: m/n 0.2247, 4.45 B a visit, LONG 61%)', hint: 'QUALIFY needs held-out <= 0.980 in both layouts; find mechanisms that pay on distinct blocks, where visits per byte are 1.8x x1.' },
  { id: 'algebra', area: 'alternative inversion algebras', hint: 'genuinely different ways to invert the BWT exactly: cycle structure and leaders, bijective/Lyndon structure, permutation factorisations, IET renormalisation (S-adic return-word hierarchy), sorting-network style batch inversion; each priced at corrected prices against the whole route it replaces.' },
  { id: 'format', area: 'bzip2 format invariants', hint: 'free information in the format: RLE1 constraints on the pre-BWT text (no 5 equal bytes; count bytes), the used-byte map, 50-symbol selector groups, block and stream CRCs, origPtr, block size; find work they let the decoder skip or batch, exactly.' },
]

const CONTEXT = [
  'You are an internal worker of the investigation explore--paid-inversion-climb (repository /home/user/mibz2; INV = ' + INV + '). One principal session holds the research lease; you are not a repository swarm peer. Never run frontier.py claim/renew/release/brief/arrive/depart; never push, open or edit PRs, dispatch workflows or request the i9; never change git refs except the one local commit your role names; write only the files your role names.',
  'BUILD-FREE: compile nothing (no cargo, rustc, lake), rebuild no corpus or capture. Python 3 with numpy on the shared captures only.',
  'Inputs (consume the compact map; do not reread the whole repository): INV/vocab/lessons-R1.md first (round-1 winners, the failure checks every body must pass, pricing errors), INV/map/*.md (stops-a, stops-b, stops-c: every prior STOP with its binding cost; live.md: active holds and pending work; prices.md, code.md, oracles.md, harness.md, theory-structure.md, theory-data.md, literature.md), INV/vocab/prices.md (measured prices and every recorded correction: read the corrections sections), INV/captures/ (load.py: 16 blocks of exact arrays L, syms, psi, walk, pos, text, thin, S, wlen, off, strips, meta; derive.py; blocks.md; callgrind.md), INV/synth/tools.py (T.HOLES, T.hole, T.budget, T.possible, T.N, T.STAGE_MS, T.FLOORS, T.atlas()), INV/synth/types.md (append any new artefact type you define), research/lean-bwt (Lean laws, cite file:line), research/cost-map (plan.py, results/*.json), and the shipped source at /home/user/scratch/pic/base/src (pin 10ffe9de12b6) where you need to know what a stage does.',
  'Objective: fresh decode_parallel on Wikidata x4 at 10 workers on the i9, now 135.9 ms (6.1 GB/s); 10 GB/s is 83.9 ms. Units: x1 CPU ms over the 233 Open blocks, route 10t_direct, release 0.5.35 (whole call 352.677 ms; bar 10.58 ms = 3%). 1 ms x1 is about 0.385 ms wall for a single-stage change, 0.322 composed. Stage x1 ms at corrected prices (vocab/prices.md): scan+huffman 37.9-39.2, mtf 32.5, pass1 34.5, arena 9.8, eliminate 18.2-24.6, seal 10.8, wire 20.42 (measured, scalar), chase ~29.2, spell+check 127.8 (in-loop spelling 31.5; output-page first touch ~55 in situ; CRC 12.75, stores 3.56, RLE1 3.63); the measured call is 329.4 ms x1 of CPU at 135.9 ms wall. x1 counts: n 209,697,662; syms 24,970,771; runs 16,320,934; m 26,567,581; strips 755,021; bands 827,858. The held-out regime differs (m/n 0.2247, 4.45 B a visit): price both.',
  'The completed map concludes that, at corrected prices, no single change of visit structure clears the bar (a removed visit saves 2.17 ns realistic; the currency law charges one dependent access per level plus 8.65 ns per new band), and that the remaining gap lies in the front, construction compute and output memory behaviour. Find what that conclusion missed, or prove it for your target.',
  'Evidence classes kept separate: PROVED (Lean file:line or exhaustive check), PRICED (counts times measured prices, derivation written; a lower bound only if every term is unavoidable), UNKNOWN. No intermediate is free: charge acquisition, construction, allocation, branches and mispredictions (3.65 ns each), instructions, memory traffic, downstream work, fallback, RLE1, CRC and first touch.',
  'SAVINGS: ceiling_ms_x1 is the optimistic charged saving (the most the body can save against the shipped stages it replaces, every cost charged at its floor); est_saving_ms_x1 is the realistic charged saving. Name the shipped stages replaced. A body that costs more than it replaces has a negative saving. A mechanism whose charged ceiling is below the 10.58 ms bar is not refined further (it may be kept for composition).',
  'STATE BOOKKEEPING RULE: for a body that skips, copies, reorders or batches work, list the state that keeps the result exact and charge producing and consuming it wherever the decoder must do so, including every unit where no saving happens. A saving counted on a subset is credited only after the work that identifies the subset is charged on the whole set. Price added random accesses at the dependent-hop or scatter price of their working set, added data-dependent branches at an argued mispredict rate, added stores with their footprint. (#4010 priced twin copies as a 19 ms win; rank logging, reverse scatter and neighbour probes cost 71.7 ms against 17.6 allowed.)',
  'NOVELTY: #4010 enumerated recombinations of the 34 known operations (best -0.10%). Each candidate must introduce a genuinely new typed operation, a new artefact type defined from reference artefacts, or a new representation of an existing artefact, inside the existing decoder, and name the fact that makes it cheaper. Recombinations are labelled so. Respect live holds (map/live.md): a candidate that draws on Pass 1, the run records or ret_start is priced on master and on #3940 head 3e28f5db and must not build a second producer of those.',
  'CALLGRIND (captures/callgrind.md) is a screening aid for per-unit work ratios only, never a measurement of time. SEPARATION: never mix search effort, charged decoder CPU and measured wall time; no new body has a wall time yet.',
  'WITNESS AND NEXT ACTION: every completed candidate carries a reproducible witness (exact script path and command, inputs, pins, key output numbers) and a next action (the cheapest step that would raise or kill it). Put scripts under INV/synth/C/scripts/.',
].join('\n\n')

const CAND = { type: 'object', properties: { key: { type: 'string' }, title: { type: 'string' }, signature: { type: 'string' }, root_sig: { type: 'string' }, new_types: { type: 'array', items: { type: 'string' } }, replaces: { type: 'string' }, mechanism: { type: 'string' }, proved: { type: 'array', items: { type: 'string' } }, unknown: { type: 'array', items: { type: 'string' } }, counts: { type: 'string' }, cost_items: { type: 'array', items: { type: 'object', properties: { what: { type: 'string' }, ms_x1: { type: 'number' }, cls: { type: 'string' } }, required: ['what', 'ms_x1'] } }, ceiling_ms_x1: { type: 'number' }, est_saving_ms_x1: { type: 'number' }, bookkeeping_ms: { type: 'number' }, uncertainty: { type: 'number' }, plausibility: { type: 'number' }, prior_records: { type: 'string' }, stop_match: { type: 'string' }, novelty: { type: 'string', enum: ['new-operation', 'new-representation', 'recombination'] }, novelty_fact: { type: 'string' }, witness: { type: 'string' }, next_action: { type: 'string' }, verdict: { type: 'string', enum: ['candidate', 'marginal', 'stop'] }, reason: { type: 'string' } }, required: ['key', 'title', 'signature', 'mechanism', 'ceiling_ms_x1', 'est_saving_ms_x1', 'bookkeeping_ms', 'novelty', 'witness', 'next_action', 'verdict', 'reason'] }
const INVENT = { type: 'object', properties: { file: { type: 'string' }, candidates: { type: 'array', items: CAND }, conclusion: { type: 'string' } }, required: ['file', 'candidates', 'conclusion'] }
const CHECK = { type: 'object', properties: { file: { type: 'string' }, key: { type: 'string' }, reproduced: { type: 'boolean' }, own_ceiling_ms_x1: { type: 'number' }, own_est_saving_ms_x1: { type: 'number' }, refuted: { type: 'boolean' }, semantics: { type: 'string', enum: ['proved', 'checked', 'unknown', 'refuted'] }, counterexample: { type: 'string' }, stop_match: { type: 'string' }, duplicate_of: { type: 'string' }, recombination: { type: 'boolean' }, plausibility: { type: 'number' }, uncertainty: { type: 'number' }, witness: { type: 'string' }, refine_hint: { type: 'string' }, verdict: { type: 'string', enum: ['candidate', 'marginal', 'stop'] }, reason: { type: 'string' } }, required: ['file', 'key', 'reproduced', 'own_ceiling_ms_x1', 'own_est_saving_ms_x1', 'refuted', 'semantics', 'plausibility', 'verdict', 'reason'] }
const FEED = { type: 'object', properties: { ingested: { type: 'array', items: { type: 'string' } }, tasks: { type: 'array', items: { type: 'object', properties: { key: { type: 'string' }, title: { type: 'string' }, sig: { type: 'string' }, brief: { type: 'string' }, prior: { type: 'string' }, source: { type: 'string' }, priority: { type: 'number' } }, required: ['key', 'title', 'brief', 'source'] } }, pending: { type: 'array', items: { type: 'string' } }, all_done: { type: 'boolean' } }, required: ['ingested', 'tasks', 'all_done'] }
const CKPT = { type: 'object', properties: { commit: { type: 'string' }, pushed: { type: 'boolean' }, verified: { type: 'boolean' }, files_remote: { type: 'number' }, note: { type: 'string' } }, required: ['commit', 'pushed', 'verified', 'note'] }

// ---------- pool, ranking, scheduling ----------
function score(c) { const h = Math.max(0, 0.5 * (num(c.est, 0) + num(c.ceiling, 0))); return num(c.p, 0.05) * h / (1 + num(c.unc, 1)) / (1 + 0.5 * (c.refinements || 0)) }
function live() { return Object.values(S.pool).filter(c => c.status === 'survivor' || c.status === 'shortlist') }
function poolTxt() {
  const lv = live().sort((a, b) => score(b) - score(a)).slice(0, 30).map(c => '- ' + c.id + ' [' + c.status + '] ' + cut(c.title, 90) + ' | ' + c.sig + ' | ceiling ' + c.ceiling + ' est ' + c.est + ' p ' + num(c.p, 0).toFixed(2) + ' (' + c.file + ')')
  const sb = Object.values(S.pool).filter(c => c.status === 'sub-bar').slice(-25).map(c => '- ' + c.id + ' [sub-bar] ' + cut(c.title, 80) + ' ceiling ' + c.ceiling)
  const pr = S.pruned.slice(-40).map(p => '- ' + p.id + ' [pruned] ' + cut(p.title, 70) + ': ' + cut(p.reason, 110))
  return ((lv.concat(sb, pr).join('\n')) || '(empty: you are among the first inventors)') + OTHER
}
const CELL_TASKS = CELLS.map((c, i) => ({ id: 'cell-' + c.id, kind: 'cell', cell: c, priority: 1 - i * 0.01 }))
if (!A.no_cells) for (const t of CELL_TASKS) if (!S.queue.some(q => q.id === t.id) && !(S.done_tasks || []).includes(t.id)) S.queue.push(t)
S.done_tasks = S.done_tasks || []

function takeExplore() {
  const q = S.queue.filter(t => !t.taken)
  if (!q.length) return null
  q.sort((a, b) => num(b.priority, 0) - num(a.priority, 0))
  q[0].taken = true
  return q[0]
}
function takeRefine() {
  const cs = live().filter(c => (c.refinements || 0) < 4 && num(c.ceiling, 0) >= BAR).sort((a, b) => score(b) - score(a))
  for (const c of cs) {
    c.priors_used = c.priors_used || []
    const avail = PRIORS.filter(p => !c.priors_used.includes(p.slug))
    if (!avail.length) continue
    const pr = avail[hashStr(c.id + ':' + (c.refinements || 0)) % avail.length]
    c.priors_used.push(pr.slug); c.refinements = (c.refinements || 0) + 1
    return { id: 'ref-' + c.id + '-' + pr.slug, kind: 'refine', parent: c.id, prior: pr }
  }
  return null
}
function nextTask(li) { return li < 2 ? (takeRefine() || takeExplore()) : (takeExplore() || takeRefine()) }

let waiters = []
function wake() { const w = waiters; waiters = []; for (const f of w) f() }
function waitWork() { return new Promise(r => waiters.push(r)) }
let stopAll = false, feedDone = false, active = 0, sinceCk = 0, finished = false, lanesLeft = LANES
let ckWaiter = null
const pendingLines = [], pendingLedger = []
function ckPoke() { if (ckWaiter && (sinceCk >= CK_EVERY || finished)) { const f = ckWaiter; ckWaiter = null; f() } }

function rootTxt() { return S.roots.map(r => r.sig + ' (budget ' + r.budget + ')').join('; ') }
function taskPrompt(t, path) {
  const pool = '\n\nPOOL so far (do not repeat a mechanism listed here; build on survivors by id; a pruned mechanism returns only if you remove its binding cost and say how):\n' + poolTxt()
  const fin = ' Write ' + path + '.md early as a skeleton (if it exists from an interrupted run, continue from it) and keep it current; as soon as it holds a completed candidate, checkpoint it locally: ' + COMMIT(path + '.md ' + INV + '/synth/C/scripts ' + INV + '/synth/types.md', 'paid-inversion-climb: ' + t.id + ' candidate') + '; commit again when you finish. Return 1-3 candidates (or one STOP candidate with the bound that kills the target).'
  if (t.kind === 'cell') return CONTEXT + '\n\nROLE: inventor for cell ' + t.cell.id + ': ' + t.cell.area + '. Directions to consider (not limits): ' + t.cell.hint + pool + '\n\nTask: read the STOPs and live holds for your cell first, then propose genuinely new exact mechanisms (new typed operations or representations) that the STOP record does not already cover, or a justified STOP for the cell. For each: the typed signature (reads->writes over RawRuns, Syms, Runs, ThinQ, Strips, Arena, Induced, Bands, Links, Tour, Output and any new type you define from reference artefacts; root_sig = the closest #4010 root), the stages it replaces, the mechanism precisely enough to reproduce its counts, exactness (PROVED / UNKNOWN; T.possible where it applies), counts on the captures with your own Python, an itemised charged cost and its bookkeeping, ceiling and realistic saving, uncertainty, plausibility, prior records and any STOP it might repeat, novelty, witness, next action and verdict.' + fin
  if (t.kind === 'seed') return CONTEXT + '\n\nROLE: inventor from a seed pick. Pick: ' + cut(t.title, 200) + ' | ' + cut(t.brief, 900) + ' (source ' + t.source + ', root ' + (t.sig || '?') + ', suggested prior ' + (t.prior || 'free') + '). Roots and budgets: ' + rootTxt() + pool + '\n\nTask: turn the pick into concrete exact bodies (or a justified STOP): typed signature, stages replaced, mechanism, exactness, counts on the captures, itemised charged cost with bookkeeping, ceiling and realistic saving, uncertainty, plausibility, prior records, novelty, witness, next action, verdict.' + fin
  if (t.kind === 'feed') return CONTEXT + '\n\nROLE: inventor from a principal feed item: ' + cut(t.title, 200) + ' | ' + cut(t.brief, 1200) + ' (source ' + t.source + ', root ' + (t.sig || '?') + ', prior ' + (t.prior || 'free') + ').' + pool + '\n\nTask: construct concrete exact bodies for it (or a justified STOP), with every field priced as above: typed signature, stages replaced, mechanism, exactness, counts, itemised charged cost with bookkeeping, ceiling, realistic saving, uncertainty, plausibility, prior records, novelty, witness, next action, verdict.' + fin
  const c = S.pool[t.parent]
  return CONTEXT + '\n\nROLE: inventor refining checked survivor ' + c.id + ' under the prior ' + t.prior.slug + ': ' + t.prior.desc + '. Survivor: ' + JSON.stringify({ id: c.id, title: c.title, signature: c.sig, mechanism: c.mechanism, ceiling: c.ceiling, est: c.est, p: c.p, bookkeeping: c.book, unknown: c.unknown, check: c.check, refine_hint: c.refine_hint, file: c.file, check_file: c.check_file }) + pool + '\n\nTask: under your prior, either remove the survivor\'s binding cost, generalise it, compose it with another survivor, or find a different exact body for the same target that is cheaper; or STOP it with the bound that kills it. Give every field priced as above (typed signature, stages replaced, mechanism, exactness, counts, itemised charged cost with bookkeeping, ceiling, realistic saving, uncertainty, plausibility, prior records, novelty, witness, next action, verdict).' + fin
}
function checkPrompt(t, cand, path, k) {
  return CONTEXT + '\n\nROLE: independent adversarial checker of ONE candidate (from task ' + t.id + '). Candidate: ' + JSON.stringify({ key: cand.key, title: cand.title, signature: cand.signature, root_sig: cand.root_sig, replaces: cand.replaces, new_types: cand.new_types, mechanism: cut(cand.mechanism, 1600), proved: cand.proved, unknown: cand.unknown, counts: cut(cand.counts, 700), cost_items: cand.cost_items, ceiling_ms_x1: cand.ceiling_ms_x1, est_saving_ms_x1: cand.est_saving_ms_x1, bookkeeping_ms: cand.bookkeeping_ms, prior_records: cut(cand.prior_records, 400), novelty: cand.novelty, novelty_fact: cut(cand.novelty_fact, 300), witness: cut(cand.witness, 400), verdict: cand.verdict }) + '\nInventor file: ' + path + '.md\n\nPOOL (for duplicate_of):\n' + poolTxt() + '\n\nTry hard to refute it, independently, with your own code: (1) reproduce its counts and its charged ceiling and realistic saving from INV/vocab/prices.md (a number you cannot reproduce is not PRICED: give your own); (2) search for a counterexample to exactness (exhaustive small blocks via T.possible and the captures, periodic and multi-cycle blocks, the primary row, the LIMIT cut, block edges, RLE1 interaction); (3) look it up in map/stops-*.md and name any STOP it repeats without removing the binding cost; (4) charge every free intermediate, bookkeeping, misprediction, lost MLP, first touch, CRC and fallback it missed; (5) judge novelty (recombination true if it only reorders, fuses or re-parameterises known stages) and duplicate_of (a pool id with the same mechanism, if any); (6) give plausibility (probability a body of this shape saves at least the bar on x1 AND held-out), uncertainty, and refine_hint (the single most valuable next refinement). Default to stop when a binding cost is unpriced and likely large. Write ' + path + '--' + k + '--check.md with your witness commands and outputs, then checkpoint it locally: ' + COMMIT(path + '--' + k + '--check.md ' + INV + '/synth/C/scripts', 'paid-inversion-climb: ' + t.id + ' candidate ' + k + ' checked') + '. Return your verdict for key ' + cand.key + '.'
}

function merge(t, inv, path, cand, k, ver) {
  S.seq++
  const id = IDP + S.seq
  const sig = cand.root_sig || cand.signature
  const ceiling = ver ? Math.min(num(cand.ceiling_ms_x1, 0), num(ver.own_ceiling_ms_x1, num(cand.ceiling_ms_x1, 0))) : num(cand.ceiling_ms_x1, 0)
  const est = ver ? Math.min(num(cand.est_saving_ms_x1, 0), num(ver.own_est_saving_ms_x1, num(cand.est_saving_ms_x1, 0))) : num(cand.est_saving_ms_x1, 0)
  const recomb = cand.novelty === 'recombination' || (ver && ver.recombination)
  let p = ver ? Math.min(num(cand.plausibility, 0.2), num(ver.plausibility, 1)) : 0.5 * num(cand.plausibility, 0.1)
  if (recomb) p *= 0.3
  const entry = { id, task: t.id, parent: t.parent || null, key: cand.key, title: cut(cand.title, 160), sig: cut(cand.signature, 120), root: cut(sig, 80), replaces: cut(cand.replaces, 160), new_types: cand.new_types || [], mechanism: cut(cand.mechanism, 700), ceiling, est, book: num(cand.bookkeeping_ms, null), p, unc: ver ? num(ver.uncertainty, num(cand.uncertainty, 1)) : num(cand.uncertainty, 1.5), novelty: recomb ? 'recombination' : cand.novelty, novelty_fact: cut(cand.novelty_fact, 240), unknown: (cand.unknown || []).slice(0, 4).map(x => cut(x, 140)), file: path + '.md', check_file: ver ? path + '--' + k + '--check.md' : null, witness: cut(cand.witness, 300), check_witness: ver ? cut(ver.witness, 300) : '', next_action: cut(cand.next_action, 240), refine_hint: ver ? cut(ver.refine_hint, 240) : '', check: ver ? { reproduced: ver.reproduced, semantics: ver.semantics, verdict: ver.verdict, stop_match: cut(ver.stop_match, 160), duplicate_of: ver.duplicate_of || null, counterexample: cut(ver.counterexample, 200), reason: cut(ver.reason, 300) } : null, refinements: 0, priors_used: t.kind === 'refine' ? [t.prior.slug] : [] }
  let reason = null
  if (cand.verdict === 'stop') reason = 'inventor STOP: ' + cut(cand.reason, 240)
  else if (!ver) reason = 'no independent check returned'
  else if (ver.refuted || ver.semantics === 'refuted') reason = 'refuted: ' + cut(ver.counterexample || ver.reason, 240)
  else if (ver.verdict === 'stop') reason = 'checker STOP: ' + cut(ver.reason, 240)
  else if (ver.duplicate_of && S.pool[ver.duplicate_of]) reason = 'duplicate of ' + ver.duplicate_of
  if (reason) { entry.status = 'pruned'; S.pruned.push({ id, task: t.id, title: entry.title, sig: entry.sig, ceiling, est, reason, file: entry.file, check_file: entry.check_file }) }
  else if (ceiling < BAR) entry.status = 'sub-bar'
  else if (est >= BAR && ver.reproduced && (ver.semantics === 'checked' || ver.semantics === 'proved')) entry.status = 'shortlist'
  else entry.status = 'survivor'
  S.pool[id] = entry
  pendingLines.push(ascii(JSON.stringify(entry)))
  pendingLedger.push('| climb' + SFX + ' | ' + (A.round || 'R01') + ' | ' + id + ' | ' + t.id + ' | ' + entry.status + ' | ceiling ' + ceiling + ' est ' + est + ' p ' + p.toFixed(2) + ' | ' + entry.file + ' |')
  log(id + ' ' + entry.status + ': ' + cut(entry.title, 80) + ' (ceiling ' + ceiling + ', est ' + est + ', p ' + p.toFixed(2) + ')')
  return entry
}

async function runTask(t) {
  S.effort.tasks++; S.effort.inventors++
  const dir = (t.kind === 'cell') ? INV + '/synth/INV1/' : INV + '/synth/C/'
  const path = dir + (t.kind === 'cell' ? t.cell.id : (TAG ? TAG + '-' : '') + normKey(t.id))
  const inv = await agent(taskPrompt(t, path), { label: 'inv:' + cut(t.id, 48), phase: 'Invent', schema: INVENT })
  if (!inv || !inv.candidates || !inv.candidates.length) { S.pruned.push({ id: 'task:' + t.id, task: t.id, title: t.id, reason: 'inventor returned nothing', file: path + '.md' }); return }
  const cands = inv.candidates.slice(0, 3)
  await parallel(cands.map((cand, i) => async () => {
    const k = i + 1
    if (cand.verdict === 'stop') { merge(t, inv, path, cand, k, { reproduced: true, own_ceiling_ms_x1: cand.ceiling_ms_x1, own_est_saving_ms_x1: cand.est_saving_ms_x1, refuted: false, semantics: 'unknown', plausibility: 0, verdict: 'stop', reason: 'inventor STOP' }); return }
    S.effort.checkers++
    const ver = await agent(checkPrompt(t, cand, path, k), { label: 'chk:' + cut(t.id, 40) + ':' + k, phase: 'Check', schema: CHECK })
    merge(t, inv, path, cand, k, ver)
    wake()
  }))
}

async function lane(li) {
  while (!stopAll) {
    if (S.effort.tasks >= MAXT) { stopAll = true; break }
    const t = nextTask(li)
    if (!t) {
      if (feedDone && active === 0) break
      await waitWork(); continue
    }
    active++
    try { await runTask(t) } catch (e) { log('task ' + t.id + ' failed: ' + cut(String(e), 160)) }
    active--
    S.done_tasks.push(t.id)
    S.queue = S.queue.filter(q => q.id !== t.id)
    sinceCk++; ckPoke(); wake()
  }
  lanesLeft--
  if (lanesLeft === 0) { finished = true; stopAll = true; wake(); ckPoke() }
}

async function feeder() {
  let idle = 0
  while (!stopAll) {
    S.effort.feeds++
    const r = await agent(CONTEXT + '\n\nROLE: feed watcher (cheap; do not invent or price anything). Sources: (a) the seed panel files ' + INV + '/synth/W00/seed-seed-dynamics.md, seed-seed-words.md and seed-seed-systems.md: a seed file is READY when it says its picks are final or complete, or when it holds picks and has not changed for 10 minutes' + (A.seed_only ? '' : '; (b) any file in ' + INV + '/synth/FEED/ (create the directory if missing)') + '. Already ingested: ' + JSON.stringify(S.ingested) + '. Check now; if nothing new is ready, poll with `sleep 60` (at most 20 times), then return with no tasks. Return as soon as at least one new source is ready, with ALL sources that are ready. For each ready source, convert every pick, decomposition or candidate into a task {key (short unique slug), title, sig (a root signature from this list when it matches, else reads->writes): ' + S.roots.map(x => x.sig).join(', ') + '; brief (at most 600 characters: what to construct or refine, with the source numbers and its plausibility), prior (one of: ' + PRIORS.map(x => x.slug).join(', ') + ', or free), source (file path), priority (the source plausibility, 0-1)}. Skip picks already covered by these pool titles: ' + Object.values(S.pool).map(c => cut(c.title, 60)).slice(-60).join(' | ') + '. Return {ingested: paths ingested now, tasks, pending: paths seen but not ready, all_done: true only if all three seed files are ingested (now or before) and FEED holds nothing new}.', { label: 'feed' + SFX + ':' + S.effort.feeds, phase: 'Feed', schema: FEED })
    if (!r) { idle++; if (idle > 3) break; continue }
    for (const f of (r.ingested || [])) if (!S.ingested.includes(f)) S.ingested.push(f)
    let added = 0
    for (const x of (r.tasks || [])) {
      const id = (String(x.source || '').includes('/FEED/') ? 'feed-' : 'seed-') + normKey(x.key || x.title)
      if (S.queue.some(q => q.id === id) || S.done_tasks.includes(id)) continue
      S.queue.push({ id, kind: id.startsWith('feed-') ? 'feed' : 'seed', title: cut(x.title, 200), sig: x.sig, brief: cut(x.brief, 1200), prior: x.prior, source: x.source, priority: 0.5 + 0.5 * num(x.priority, 0.2) })
      added++
    }
    if (added) { log('feed: ' + added + ' tasks from ' + (r.ingested || []).join(', ')); idle = 0; wake() } else idle++
    if (r.all_done && idle >= 2 && active === 0 && !S.queue.some(q => !q.taken)) break
  }
  feedDone = true; wake()
}

function rankTxt(n) {
  const sl = Object.values(S.pool).filter(c => c.status === 'shortlist').sort((a, b) => score(b) - score(a))
  const sv = Object.values(S.pool).filter(c => c.status === 'survivor').sort((a, b) => score(b) - score(a))
  const sb = Object.values(S.pool).filter(c => c.status === 'sub-bar').sort((a, b) => num(b.ceiling, 0) - num(a.ceiling, 0))
  const row = c => '| ' + c.id + ' | ' + cut(c.title, 70).replace(/\|/g, '/') + ' | ' + cut(c.sig, 40).replace(/\|/g, '/') + ' | ' + c.ceiling + ' | ' + c.est + ' | ' + num(c.p, 0).toFixed(2) + ' | ' + (c.novelty || '') + ' | ' + cut(c.next_action, 90).replace(/\|/g, '/') + ' | ' + c.file + ' |'
  const head = ['| id | mechanism | signature | ceiling ms x1 | est saving ms x1 | p | novelty | next action | file |', '|---|---|---|---:|---:|---:|---|---|---|']
  return ['# Climb ranking' + (TAG ? ' (instance ' + TAG + ')' : '') + ' (checkpoint ' + n + ')', '', 'Tasks done ' + S.effort.tasks + ' of ' + MAXT + '; search effort: inventors ' + S.effort.inventors + ', checkers ' + S.effort.checkers + ', feed polls ' + S.effort.feeds + ' (search effort is never charged to the decoder).', 'Savings are charged decoder CPU in x1 ms (bar 10.58), from counts and measured prices; none is a measured wall time. Native implementation and timing stay held until the blind calibration in ../synth/CAL passes.', '', '## Shortlist (realistic saving >= bar, reproduced, semantics checked or proved)', ''].concat(sl.length ? head.concat(sl.map(row)) : ['(none yet)'])
    .concat(['', '## Survivors (charged ceiling >= bar), best first', ''], sv.length ? head.concat(sv.map(row)) : ['(none yet)'])
    .concat(['', '## Below the bar (kept for composition, not refined)', ''], sb.map(c => '- ' + c.id + ' ' + cut(c.title, 90) + ': ceiling ' + c.ceiling + ', est ' + c.est + ' (' + c.file + ')'))
    .concat(['', '## Pruned (' + S.pruned.length + ')', ''], S.pruned.slice(-60).map(p => '- ' + p.id + ' ' + cut(p.title, 80) + ': ' + cut(p.reason, 200) + ' (' + p.file + ')'))
    .concat(['', '## Queue', ''], S.queue.filter(q => !q.taken).map(q => '- ' + q.id + ' (' + q.kind + ', priority ' + num(q.priority, 0).toFixed(2) + ')'))
    .concat(['', 'Resume: rebuild args.state from pool.jsonl (one JSON object per candidate) and queue.json, then relaunch synth/workflow/pic-climb.js. Replay a candidate: read its file and check file; rerun its witness command from /home/user/mibz2.']).join('\n') + '\n'
}

async function checkpoint(final) {
  const lines = pendingLines.splice(0), ledger = pendingLedger.splice(0)
  const n = S.checkpoints.length + 1
  const block = lines.length ? lines.join('\n') + '\n' : ''
  const h = hex(hashStr(block))
  const queue = ascii(JSON.stringify(S.queue.filter(q => !q.taken).map(q => ({ id: q.id, kind: q.kind, title: q.title, sig: q.sig, brief: q.brief, prior: q.prior && q.prior.slug ? q.prior.slug : q.prior, source: q.source, priority: q.priority, cell: q.cell ? q.cell.id : undefined })), null, 1)) + '\n'
  const ck = await agent('ROLE: checkpoint writer ' + n + ' of the climb' + SFX + ' in explore--paid-inversion-climb (internal worker; never run frontier.py claim/renew/release/brief/arrive/depart; never open PRs or dispatch workflows). Work in /home/user/mibz2. INV = ' + INV + '.\n1. Append EXACTLY the text between the POOL markers to INV/synth/pool' + SFX + '.jsonl (create it if missing; ' + lines.length + ' lines). Verify the appended text with: python3 -c "import sys;h=0x811c9dc5\nfor b in sys.stdin.buffer.read(): h^=b; h=(h*0x01000193)&0xffffffff\nprint(\'%08x\'%h)" < (the appended part) - it must print ' + h + ' (write it with a Python heredoc so nothing is altered).\n<<<POOL\n' + block + 'POOL>>>\n2. Write INV/synth/queue' + SFX + '.json with exactly:\n<<<QUEUE\n' + queue + 'QUEUE>>>\n3. Write INV/synth/RANK' + SFX + '.md with exactly:\n<<<RANK\n' + rankTxt(n) + 'RANK>>>\n4. Append these rows at the end of INV/LEDGER.md, one per line:\n' + ledger.join('\n') + '\n5. Hold the shared git lock for steps 5 and 6 (run them inside flock /home/user/scratch/pic/git.lock -c \'...\'): git -C /home/user/mibz2 add ' + INV + ' ; git -C /home/user/mibz2 -c user.name="Louis Maddox" -c user.email="louismmx@gmail.com" commit -q -m "paid-inversion-climb: climb' + SFX + ' checkpoint ' + n + '" -- ' + INV + ' (no trailers of any kind; if nothing to commit, continue).\n6. Push the dev branch only: for i in 1 2 3 4; do git -C /home/user/mibz2 push -q origin ' + BRANCH + ' && break; sleep $((2**i)); done. If rejected because the remote has commits the local branch lacks: git fetch origin ' + BRANCH + ' && git merge --no-edit FETCH_HEAD, then push again. No PR, no other branch, no CI.\n7. Verify: git ls-remote origin refs/heads/' + BRANCH + ' must equal git rev-parse HEAD; then fetch the branch into a fresh empty repository under /tmp/claude-0/s/467982003294/scratchpad/verify-climb' + SFX + '-' + n + ' and require that git ls-tree -r of ' + INV + ' is identical between local HEAD and FETCH_HEAD. Return commit sha, pushed, verified, files_remote and a short note.', { label: 'ckpt' + SFX + ':' + n, phase: 'Checkpoint', schema: CKPT })
  S.checkpoints.push({ n, commit: ck ? ck.commit : null, verified: ck ? ck.verified : false, lines: lines.length })
  if (!ck) { for (const l of lines) pendingLines.push(l); for (const l of ledger) pendingLedger.push(l) }
  log('checkpoint ' + n + ': ' + (ck ? ck.commit + ' verified=' + ck.verified : 'FAILED, lines carried to the next checkpoint'))
}

async function checkpointer() {
  while (true) {
    if (!(sinceCk >= CK_EVERY || finished)) await new Promise(r => { ckWaiter = r })
    sinceCk = 0
    await checkpoint(finished)
    if (finished) break
  }
}

phase('Invent')
log('climb starts: ' + S.queue.length + ' queued tasks, ' + LANES + ' lanes, up to ' + MAXT + ' tasks; feed watches the seed files and ' + INV + '/synth/FEED/')
const thunks = []
for (let i = 0; i < LANES; i++) thunks.push(() => lane(i))
if (A.no_feed) feedDone = true; else thunks.push(() => feeder())
thunks.push(() => checkpointer())
await parallel(thunks)
const pool = Object.values(S.pool)
return {
  tasks: S.effort.tasks, effort: S.effort, checkpoints: S.checkpoints,
  shortlist: pool.filter(c => c.status === 'shortlist').map(c => ({ id: c.id, title: c.title, sig: c.sig, ceiling: c.ceiling, est: c.est, p: c.p, file: c.file })),
  survivors: pool.filter(c => c.status === 'survivor').sort((a, b) => score(b) - score(a)).slice(0, 20).map(c => ({ id: c.id, title: c.title, sig: c.sig, ceiling: c.ceiling, est: c.est, p: c.p, file: c.file })),
  sub_bar: pool.filter(c => c.status === 'sub-bar').length, pruned: S.pruned.length,
  queue: S.queue.filter(q => !q.taken).map(q => q.id),
}
