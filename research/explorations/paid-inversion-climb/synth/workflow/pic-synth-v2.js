export const meta = {
  name: 'pic-synth',
  description: 'Proof-and-cost-guided operation-level synthesis search for cheaper exact bzip2 inversion: seeded from #4010 missing-operation signatures, build-free expansion under distinct priors, independent bound checks, pruning, dedupe, ratchet, adversarial review, finalist lane, verified checkpoints each wave',
  whenToUse: 'paid-inversion-climb synthesis rounds; resume with args.state from synth/state.json',
  phases: [
    { title: 'Seed', detail: 'independent priors pick missing-operation roots and first decompositions' },
    { title: 'Expand', detail: 'build-free bodies under distinct mathematical priors' },
    { title: 'Check', detail: 'independent reproduction of counts, bounds and semantics' },
    { title: 'Review', detail: 'adversarial cost and exactness review of top survivors' },
    { title: 'Lane', detail: 'standalone constructor/replay harness for finalists (callgrind proxies)' },
    { title: 'Checkpoint', detail: 'state, manifest, ledger, local commit, dev-branch push, verified fetch' },
  ],
}

const A = args || {}
const INV = 'research/explorations/paid-inversion-climb'
const S = A.state
const W0 = A.wave_start || 1
const WAVES = A.waves || 3
const SLOTS = Math.min(A.slots || 16, 16)
const KMAX = A.max_nodes || 6
const pad = (w) => String(w).padStart(2, '0')
S.nodes = S.nodes || {}; S.library = S.library || {}; S.incumbents = S.incumbents || {}
S.pruned = S.pruned || []; S.seen_keys = S.seen_keys || []; S.priors_used = S.priors_used || {}
S.lanes = S.lanes || {}; S.checkpoints = S.checkpoints || []

const CHAIN = [
  ['scan+huffman', ['RawRuns'], ['Syms'], 41.586], ['mtf', ['Syms'], ['Runs'], 32.537],
  ['pass1', ['Runs'], ['ThinQ', 'Strips'], 34.534], ['arena', ['Strips'], ['Arena'], 9.819],
  ['eliminate', ['Arena'], ['Induced'], 32.666], ['seal', ['Induced'], ['Bands'], 10.766],
  ['wire', ['Bands', 'ThinQ'], ['Links'], 13.312], ['chase', ['Links'], ['Tour'], 42.644],
  ['spell+check', ['Tour'], ['Output'], 127.829],
]
function replaced(reads, writes) {
  const have = new Set(reads), need = new Set(writes.filter(x => !have.has(x))), ops = []
  for (let i = CHAIN.length - 1; i >= 0; i--) {
    const [name, r, w, ms] = CHAIN[i]
    if (w.some(x => need.has(x))) { ops.unshift([name, ms]); w.forEach(x => need.delete(x)); r.forEach(x => { if (!have.has(x)) need.add(x) }) }
  }
  return ops
}
function rootOf(sig) { return S.roots.find(r => r.sig === sig) }
function budgetEff(sig) { const r = rootOf(sig); if (!r) return 0; const inc = S.incumbents[sig]; return inc ? Math.min(r.budget, inc.est - 0.5) : r.budget }
function score(n) { return (n.plausibility || 0.05) * Math.max(0, budgetEff(n.sig) - (n.lb || 0)) / (1 + (n.uncertainty == null ? 1 : n.uncertainty)) / (1 + 0.5 * ((n.effort && n.effort.expansions) || 0)) }
function hashStr(s) { let h = 0x811c9dc5; for (let i = 0; i < s.length; i++) { h ^= s.charCodeAt(i); h = Math.imul(h, 0x01000193) >>> 0 } return h >>> 0 }
function hex(h) { return h.toString(16).padStart(8, '0') }
function ascii(s) { return s.replace(/[^\x00-\x7e]/g, c => '\\u' + c.charCodeAt(0).toString(16).padStart(4, '0')) }
function cut(s, k) { s = String(s == null ? '' : s); return s.length > k ? s.slice(0, k) + '...' : s }
function normKey(k) { return String(k || '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') }
function cstep(st) { return { kind: st.kind, name: cut(st.name, 80), reads: st.reads, writes: st.writes, lb_ms: st.lb_ms, est_ms: st.est_ms, semantics: st.semantics, note: cut(st.note, 160) } }
function cnode(n) { return { id: n.id, parent: n.parent, sig: n.sig, key: n.key, title: cut(n.title, 140), steps: (n.steps || []).map(cstep), lb: n.lb, est: n.est, unc: n.uncertainty, p: n.plausibility, status: n.status, complete: n.complete, semantics: n.semantics, prior: n.prior, file: n.file, check_file: n.check_file, falsifier: cut(n.falsifier, 200), unknown: (n.unknown || []).slice(0, 4).map(x => cut(x, 140)), reviews: n.reviews, lane: n.lane, novelty: n.novelty, novelty_fact: n.novelty_fact, witness: n.witness, next_action: n.next_action, effort: n.effort } }
function rootLine(r) { const rep = replaced(r.reads, r.writes); return r.sig + ' | budget ' + r.budget + ' ms | ' + r.unit + ' ' + r.ns_per_unit + ' ns/unit | replaces ' + rep.map(x => x[0] + ' ' + x[1]).join(', ') }

const PRIORS = [
  { slug: 'iet-dynamics', desc: 'LF and psi as interval exchanges on L-runs: Rauzy-Veech induction, first returns, Kakutani towers, induced maps, return-time functions; what elimination computes and what another target set or induction order would make cheap' },
  { slug: 'words-repetitions', desc: 'combinatorics on words: LZ77/LZ-End parses, maximal repeats, runs, left/right maximality exposed by L-runs; phrase copies and their exit states' },
  { slug: 'succinct-rank', desc: 'rank/select, sampling, the toehold lemma, wavelet structures; positions and ranks by counting from per-byte counts Pass 1 already has' },
  { slug: 'perm-cycles', desc: 'permutation algebra: cycle structure, conjugation, cycle leaders, pointer jumping and list ranking (Wyllie, Anderson-Miller), splitting the single cycle into independently walkable segments' },
  { slug: 'grammar-slp', desc: 'grammar compression and straight-line programs, induced sorting run backwards, DAG-compressed words, sharing word structure across visits' },
  { slug: 'order-monotone', desc: 'order theory: monotone maps on context intervals (psi^l order-preserving on I_P), merge-path, sorted transport, the near-monotonicity of psi_m (0.8% descents), descent decompositions' },
  { slug: 'simd-streaming', desc: 'data-parallel and streaming algorithms: prefix sums, segmented scans, scatter/gather, bit-parallelism, branch-free formulations (a mispredict costs 3.65 ns), vectorising per-visit or per-run work' },
  { slug: 'memory-locality', desc: 'memory hierarchy: blocking, radix partitioning, cache-oblivious layouts, first touch and pages, memory-level parallelism; making dependent hops L1-resident or sequential' },
  { slug: 'automata-context', desc: 'automata and context models: the BWT as a context tree, De Bruijn graphs, finite-state transducers, deterministic local elimination rules (bipartite and de Bruijn eliminations in Lean)' },
  { slug: 'algebraic-linear', desc: 'algebra: monoid homomorphisms and parallel prefix over composition, CRC linearity over GF(2), affine transport, semigroup actions replacing sequential composition by associative reductions' },
  { slug: 'statistics-data', desc: 'data-driven structure of Wikidata JSON (80% literal visits, about 276 distinct LONG words a block), frequency-specialised paths, speculate-and-verify with a paid fallback' },
  { slug: 'graph-contraction', desc: 'graph algorithms: list and tree contraction, random-mate, independent-set contraction (Lean colouring bounds), Euler-tour techniques on the tour graph' },
  { slug: 'fusion-representation', desc: 'compiler view: fusing adjacent stages, removing materialised intermediates, changing representation width (u16 vs u32 links, packed codes), moving work to where it is cheaper' },
  { slug: 'format-invariants', desc: 'bzip2 format knowledge: what MTF/RLE2/Huffman symbols reveal about L-runs and the BWT (MTF zero-runs are L-runs), encoder guarantees, cross-stage reuse (Syms straight to Strips)' },
  { slug: 'counting-placement', desc: 'counting and placement: positions by counting rather than walking, prefix counts, deferred placement via edited_length, count-then-place, layout independence' },
  { slug: 'speculation-repair', desc: 'dataflow and speculation: speculative parallel walks with cheap repair, anchors and stitching, pipelining across blocks and workers, decoupling dependent chains' },
]

const CONTEXT = [
  'You are an internal worker of the investigation explore--paid-inversion-climb (repository /home/user/mibz2; investigation directory INV = research/explorations/paid-inversion-climb). One principal session holds the research lease; you are not a repository swarm peer. Hard rules: never run frontier.py claim/renew/release/brief/arrive/depart; never push, open or edit PRs, dispatch workflows or request the i9; never change git refs or commit; write only the file(s) your role names (and you may append new artefact types to INV/synth/types.md).',
  'Build-free unless your role says otherwise: compile nothing (no cargo, rustc, lake), rebuild no corpus or capture; Python 3 with numpy on the shared inputs only. Do not reread the repository broadly: use the compact map and the specific files it cites.',
  'Objective: fresh decode_parallel on Wikidata x4 (i9, ten threads, direct route) from 6.1 GB/s toward 10 GB/s. Pricer units: x1 CPU ms over the 233 Open Wikidata blocks, route 10t_direct, release 0.5.35. Whole call 352.677 ms; materiality bar 10.58 ms (3%). Stage costs x1 ms: scan+huffman 41.586, mtf 32.537, pass1 34.534, arena 9.819, eliminate 32.666, seal 10.766, wire 13.312, chase 42.644, spell+check 127.829. Floors every Output writer pays: first touch 41.34, CRC 10.09, stores 3.56. x1 counts: n 209,697,662; syms 24,970,771; runs 16,320,934; m (thin rows = tour visits) 26,567,581; strips 755,021; bands 827,858.',
  'A root is a missing-operation signature reads -> writes from #4010s typed-hole table. Its budget (x1 ms) is the most a body may cost IN TOTAL and still save the 3% bar against the best program without it. A body lb_ms and est_ms are its TOTAL cost (every step, floors included), directly comparable with the budget.',
  'Shared inputs (read-only): INV/synth/README.md (the search contract); INV/synth/tools.py (T.HOLES, T.hole, T.budget, T.possible with extra new-artefact definitions, T.N, T.STAGE_MS, T.FLOORS, T.atlas()); INV/synth/types.md; INV/captures/load.py (16 dev blocks with exact arrays L, psi, walk, pos, text, thin, S, wlen, off, strips, syms, validated against production counts; INV/captures/blocks.md); INV/vocab/prices.md (measured primitive prices, ns at ten threads); INV/map/*.md (the compact foundation map: prior STOPs in stops-a/b/c.md, live work and holds in live.md, oracles and Lean laws in oracles.md, prices in prices.md, code seams in code.md, and whichever theory/literature/harness parts exist now); frontier/dead-ends.tsv for exact STOP rows; research/lean-bwt/LeanBwt for PROVED citations; research/explorations/bulk-operation-synthesis and research/explorations/synth-operation-holes (holes.py, PLAN.md, README.md, results/). Python: run from /home/user/mibz2 with import sys; sys.path.insert(0, "research/explorations/paid-inversion-climb/synth"); import tools as T; from load import blocks, load.',
  'Evidence classes, kept separate in your file and output: PROVED (a Lean theorem by file:line, or an exhaustive finite check; a T.possible refutation proves impossibility); PRICED (counts from captures or aggregates times measured prices, derivation written; a lower bound only if every term is unavoidable for the body as stated); UNKNOWN (all else, including cost-map forecasts). No intermediate is free: charge acquisition, construction, allocation, branches and mispredictions (3.65 ns each), instructions, memory traffic, downstream work, fallback, RLE1, CRC and first touch.',
  'Durability: write your file within your first few actions (a skeleton naming the candidate and its status), then keep it current as results arrive; another session must be able to resume from it alone.',
].join('\n\n')

const CALIBRATED = !!A.calibrated
const RULES2 = [
  'NOVELTY: #4010s enumerator already recombined the 34 known operations and found nothing better than -0.10%. Each child must introduce a genuinely new typed operation or representation: a new artefact type (defined from reference artefacts), a new semantics for an existing signature, or a new representation of an existing artefact (layout, encoding, order, granularity), and name the mathematical fact that makes it cheaper. A child that only reorders, fuses or re-parameterises existing stages is a recombination: say so in novelty; it is deprioritised unless its representation change is itself new.',
  'STATE BOOKKEEPING RULE: for a body that skips, copies, reorders or batches work (visits, runs, strips, phrases), list the state that keeps the result exact (ranks or positions at boundaries, rank logs, scatters to visits, neighbour or partner probes, flag bits and their construction, lengths and offsets for placement, fallback detection) and charge producing and consuming it wherever the decoder must do so, including every visit, run or row where no saving happens. A saving counted on a subset is credited only after the work that identifies the subset has been charged on the whole set. Price added random accesses at the dependent-hop or scatter price of their working set (rand_hop_* in the atlas), added data-dependent branches at an argued mispredict rate times branch_miss, and added stores with their cache footprint. State the ratio of the body per-unit work to the shipped kernel per-unit work and justify it. (This rule exists because #4010 priced twin copies as a 19 ms win while rank logging, reverse scatter and neighbour probes cost 71.7 ms against 17.6 allowed.)',
  'CALLGRIND: INV/captures/callgrind.md gives the shipped kernels deterministic instruction and simulated-mispredict counts per stage on three capture blocks. Use it as a shared screening aid for per-unit work ratios, never as a substitute for measured performance: it sees no memory stalls and its branch predictor is not the i9s.',
  'WITNESS AND NEXT ACTION: every hypothesis you complete carries a reproducible witness (the exact script path and command, its inputs and pins, the key output numbers or a hash) and a next action (the cheapest step that would raise or kill it). Write both into your file as soon as the hypothesis is complete, before moving on.',
  'SEPARATION: keep three quantities apart and never mix them: search effort (agents and expansions, never charged to the decoder), charged decoder CPU (x1 ms priced from counts and measured prices) and measured whole-call wall time (only from serial matched screens; no new body has one yet).',
].join('\n\n')

const STEP = { type: 'object', properties: { kind: { type: 'string', enum: ['existing', 'library', 'new', 'open'] }, name: { type: 'string' }, reads: { type: 'array', items: { type: 'string' } }, writes: { type: 'array', items: { type: 'string' } }, lb_ms: { type: 'number' }, est_ms: { type: 'number' }, semantics: { type: 'string', enum: ['proved', 'checked', 'unchecked', 'refuted'] }, note: { type: 'string' } }, required: ['kind', 'name', 'reads', 'writes', 'lb_ms', 'est_ms', 'semantics'] }
const STRS = { type: 'array', items: { type: 'string' } }
const NEWTYPE = { type: 'object', properties: { name: { type: 'string' }, definition: { type: 'string' }, unit: { type: 'string' }, x1_count: { type: 'number' } }, required: ['name', 'definition'] }
const SEED = { type: 'object', properties: { file: { type: 'string' }, picks: { type: 'array', items: { type: 'object', properties: { sig: { type: 'string' }, plausibility: { type: 'number' }, why: { type: 'string' }, prior_records: STRS, decompositions: { type: 'array', items: { type: 'object', properties: { key: { type: 'string' }, title: { type: 'string' }, steps: { type: 'array', items: STEP }, lb_ms: { type: 'number' }, est_ms: { type: 'number' }, uncertainty: { type: 'number' }, plausibility: { type: 'number' }, complete: { type: 'boolean' }, new_types: { type: 'array', items: NEWTYPE }, note: { type: 'string' } }, required: ['key', 'title', 'steps', 'lb_ms', 'est_ms', 'uncertainty', 'plausibility'] } } }, required: ['sig', 'plausibility', 'why', 'decompositions'] } } }, required: ['file', 'picks'] }
const CHILD = { type: 'object', properties: { key: { type: 'string' }, title: { type: 'string' }, sig: { type: 'string' }, steps: { type: 'array', items: STEP }, lb_ms: { type: 'number' }, est_ms: { type: 'number' }, uncertainty: { type: 'number' }, plausibility: { type: 'number' }, complete: { type: 'boolean' }, proved: STRS, priced: STRS, unknown: STRS, counterexamples: STRS, falsifier: { type: 'string' }, prior_records: STRS, new_types: { type: 'array', items: NEWTYPE }, reference_body: { type: 'string' }, novelty: { type: 'string', enum: ['new-operation', 'new-representation', 'recombination'] }, novelty_fact: { type: 'string' }, witness: { type: 'string' }, next_action: { type: 'string' }, verdict: { type: 'string', enum: ['promising', 'marginal', 'prune'] }, reason: { type: 'string' } }, required: ['key', 'title', 'sig', 'steps', 'lb_ms', 'est_ms', 'uncertainty', 'plausibility', 'complete', 'novelty', 'witness', 'next_action', 'verdict', 'reason'] }
const EXPAND = { type: 'object', properties: { file: { type: 'string' }, children: { type: 'array', items: CHILD }, notes: { type: 'string' } }, required: ['file', 'children'] }
const CHECK = { type: 'object', properties: { file: { type: 'string' }, verdicts: { type: 'array', items: { type: 'object', properties: { key: { type: 'string' }, lb_reproduced: { type: 'boolean' }, lb_ms: { type: 'number' }, est_ms: { type: 'number' }, semantics: { type: 'string', enum: ['proved', 'checked', 'refuted', 'unknown'] }, prune: { type: 'boolean' }, reason: { type: 'string' }, stop_match: { type: 'string' }, plausibility: { type: 'number' }, witness: { type: 'string' }, recombination: { type: 'boolean' } }, required: ['key', 'lb_reproduced', 'lb_ms', 'est_ms', 'semantics', 'prune', 'reason', 'plausibility'] } } }, required: ['file', 'verdicts'] }
const REVIEW = { type: 'object', properties: { file: { type: 'string' }, reviews: { type: 'array', items: { type: 'object', properties: { id: { type: 'string' }, survive: { type: 'boolean' }, plausibility: { type: 'number' }, lb_ms: { type: 'number' }, est_ms: { type: 'number' }, hidden_costs: STRS, reason: { type: 'string' } }, required: ['id', 'survive', 'plausibility', 'lb_ms', 'est_ms', 'reason'] } } }, required: ['file', 'reviews'] }
const LANE = { type: 'object', properties: { file: { type: 'string' }, id: { type: 'string' }, exact: { type: 'boolean' }, blocks_checked: { type: 'number' }, ir_ratio: { type: 'number' }, mispredict_ratio: { type: 'number' }, est_ms: { type: 'number' }, verdict: { type: 'string', enum: ['integrate', 'stop', 'inconclusive'] }, reason: { type: 'string' }, source_dir: { type: 'string' }, replay: { type: 'string' } }, required: ['file', 'id', 'exact', 'verdict', 'reason'] }
const CKPT = { type: 'object', properties: { commit: { type: 'string' }, pushed: { type: 'boolean' }, verified: { type: 'boolean' }, files_remote: { type: 'number' }, note: { type: 'string' } }, required: ['commit', 'pushed', 'verified', 'note'] }

function prunedTxt() { return S.pruned.slice(-80).map(p => '- ' + p.sig + ' | ' + p.key + ': ' + cut(p.reason, 160)).join('\n') || '(none yet)' }
function libTxt() { return Object.entries(S.library).map(([k, v]) => '- ' + k + ' ' + v.sig + ' ' + cut(v.title, 100) + ' est ' + v.est + ' (' + v.file + ')').join('\n') || '(empty)' }
function incTxt() { return Object.entries(S.incumbents).map(([k, v]) => '- ' + k + ': ' + v.id + ' est ' + v.est).join('\n') || '(none)' }

// ---------------- Seed ----------------
if (!Object.keys(S.nodes).length) {
  phase('Seed')
  const rootsTxt = S.roots.map(rootLine).join('\n')
  const LENSES = [
    { slug: 'seed-dynamics', desc: 'interval-exchange dynamics, permutation and cycle algebra, order theory and monotone transport' },
    { slug: 'seed-words', desc: 'combinatorics on words, grammar compression, succinct rank/select, automata and context trees' },
    { slug: 'seed-systems', desc: 'SIMD and streaming, memory locality, bzip2 format invariants, stage fusion and representation, speculation and placement' },
  ]
  const seeds = await parallel(LENSES.map(L => () => agent(CONTEXT + '\n\nROLE: seeding panel member (' + L.slug + ': ' + L.desc + '), wave 0. Missing-operation signatures (possible on the exhaustive suite, minimal, positive direct budget), with their paid budgets and the current stages each replaces:\n' + rootsTxt + '\n\nChoose up to 8 roots where an exact body that fits the budget most plausibly exists, given the STOP record and live work (respect live holds in map/live.md: do not choose work a live hold owns unless your body is disjoint from it), and where your lens supplies a mechanism. Broad roots (whole decoder) are allowed but their plausibility must reflect how much must be invented. For each pick: plausibility p (calibrated: the STOP record is dense; most roots deserve p < 0.2); why (the structural fact of the data or semantics that could make it cheaper, with a capture count where you can compute one quickly); prior records (STOP rows or PRs that bound it); and 1-3 decompositions: typed step sequences (existing stages, new operations with new artefact types defined from reference artefacts, open sub-holes) with a first whole-body lb and est in x1 ms, uncertainty and plausibility, each keyed by a short mechanism slug. Write INV/synth/W00/seed-' + L.slug + '.md first as a skeleton and then in full. Return the structured picks.', { label: L.slug, phase: 'Seed', schema: SEED })))
  const bySig = {}
  for (const s of seeds.filter(Boolean)) for (const p of (s.picks || [])) {
    if (!rootOf(p.sig)) { log('seed pick with unknown signature dropped: ' + p.sig); continue }
    (bySig[p.sig] = bySig[p.sig] || []).push({ p, file: s.file })
  }
  let i = 0
  for (const [sig, picks] of Object.entries(bySig)) {
    const r = rootOf(sig); const id = 'R' + (++i)
    const pl = picks.reduce((a, x) => a + (x.p.plausibility || 0), 0) / LENSES.length
    const lb0 = r.writes.includes('Output') ? 54.99 : 0
    S.nodes[id] = { id, parent: null, sig, key: 'root', title: 'root ' + sig, steps: [{ kind: 'open', name: 'body', reads: r.reads, writes: r.writes, lb_ms: lb0, est_ms: 0, semantics: 'unchecked' }], lb: lb0, est: null, uncertainty: 1.5, plausibility: pl, status: 'open', complete: false, semantics: 'unknown', prior: 'seed', file: picks.map(x => x.file).join(', '), why: picks.map(x => cut(x.p.why, 200)) }
    let j = 0
    for (const x of picks) for (const d of (x.p.decompositions || [])) {
      const dk = sig + '|' + normKey(d.key)
      if (S.seen_keys.includes(dk)) continue
      S.seen_keys.push(dk)
      const nid = id + '.' + (++j)
      S.nodes[nid] = { id: nid, parent: id, sig, key: d.key, title: d.title, steps: d.steps, lb: Math.max(d.lb_ms || 0, lb0), est: d.est_ms, uncertainty: d.uncertainty, plausibility: d.plausibility, status: 'open', complete: !!d.complete, semantics: 'unchecked', prior: 'seed', file: x.file, new_types: d.new_types }
    }
  }
  log('seeded ' + i + ' roots, ' + (Object.keys(S.nodes).length - i) + ' decompositions')
}

// ---------------- Waves ----------------
const lanes = []
let inFlight = 0
function launchLane(n, ww) {
  inFlight++; n.status = 'lane'
  const p = agent(CONTEXT.replace('Build-free unless your role says otherwise', 'You are the NARROW NATIVE LANE: the build-free rule is lifted for you only as stated here') + '\n\nROLE: narrow native lane for finalist ' + n.id + '. You MAY build ONE minimal standalone Rust crate in /home/user/scratch/pic/lane/' + n.id + '/ (release profile, incremental builds, CARGO_TARGET_DIR=/home/user/scratch/pic/lane/target shared by all lanes), and may depend on mibz2 at /home/user/scratch/pic/base by path for public helpers (never modify that worktree or the repository src). Do not build the decoder, do not run cargo check/clippy/fmt or test suites, and do not time wall-clock (other agents share the CPU): use valgrind --tool=callgrind --branch-sim=yes (or cachegrind) instruction and branch-miss counts as noise-free proxies.\nFinalist: ' + JSON.stringify(cnode(n)) + '\nBuild its new steps (the constructor) and a replay that consumes the constructed artefact, on the captures (L at /home/user/scratch/pic/captures/<tag>-b<idx>.L with meta in meta-*.jsonl; derived arrays in /home/user/scratch/pic/captures/derived/<tag>-b<idx>/*.npy, or recompute from L). Exactness: all 16 capture blocks must reproduce ground truth (text and the block CRC after RLE1 decoding, tour and word arrays as relevant). Cost proxy: Ir and branch misses per unit for constructor plus replay on 3 blocks, against the production work it replaces measured the same way (a small driver calling the pinned mibz2 public API on the same blocks, callgrind --toggle-collect on the replaced functions), converted to ms x1 with the production stage ms x1 per Ir. Copy your source to INV/synth/lane/' + n.id + '/ and write INV/synth/lane/' + n.id + '.md (what was built, exactness table, counts, conversion, verdict, exact replay commands). verdict: integrate (exact, and the constructor proxy cost inside the effective budget ' + budgetEff(n.sig) + ' ms with margin), stop, or inconclusive.', { label: 'lane:' + n.id, phase: 'Lane', schema: LANE })
    .then(r => { inFlight--; n.lane = r ? { verdict: r.verdict, exact: r.exact, est_ms: r.est_ms, file: r.file, reason: cut(r.reason, 300) } : { verdict: 'failed' }; n.status = r && r.verdict === 'integrate' ? 'lane-pass' : 'lane-stop'; S.lanes[n.id] = n.lane; return r }, e => { inFlight--; n.status = 'lane-stop'; n.lane = { verdict: 'failed', reason: cut(String(e), 200) }; S.lanes[n.id] = n.lane; return null })
  lanes.push(p)
}

for (let w = W0; w < W0 + WAVES; w++) {
  const ww = pad(w)
  phase('Expand')
  const elig = Object.values(S.nodes).filter(n => n.status === 'open' && (S.priors_used[n.id] || []).length < PRIORS.length)
  elig.sort((a, b) => score(b) - score(a))
  const top = elig.slice(0, KMAX).filter(n => score(n) > 0)
  if (!top.length) { log('wave ' + w + ': frontier exhausted'); break }
  const tot = top.reduce((s, n) => s + score(n), 0)
  const alloc = top.map(n => Math.max(1, Math.min(4, Math.round(SLOTS * score(n) / tot))))
  while (alloc.reduce((a, b) => a + b, 0) > SLOTS) { const i = alloc.indexOf(Math.max(...alloc)); alloc[i]-- }
  const assignments = []
  top.forEach((n, i) => {
    const used = new Set(S.priors_used[n.id] || [])
    const avail = PRIORS.filter(p => !used.has(p.slug))
    const off = hashStr(n.id + ':' + w) % Math.max(1, avail.length)
    for (let k = 0; k < alloc[i] && k < avail.length; k++) { const pr = avail[(off + k) % avail.length]; assignments.push({ node: n, prior: pr }); used.add(pr.slug) }
    S.priors_used[n.id] = Array.from(used)
  })
  log('wave ' + w + ': ' + top.length + ' nodes, ' + assignments.length + ' slots: ' + top.map((n, i) => n.id + '(' + score(n).toFixed(1) + ')x' + alloc[i]).join(' '))

  const explored = (n) => Object.values(S.nodes).filter(x => x.parent === n.id || (x.parent && x.parent === n.parent)).map(x => x.key).join(', ') || '(none)'
  const results = await pipeline(assignments,
    (a) => agent(CONTEXT + '\n\n' + RULES2 + '\n\nROLE: expansion worker, wave ' + w + '. Your mathematical prior: ' + a.prior.slug + ': ' + a.prior.desc + '. Work within this prior: your value is a mechanism the other priors would not produce.\nNode to expand: ' + JSON.stringify(cnode(a.node)) + '\nRoot: ' + rootLine(rootOf(a.node.sig)) + ' (effective budget ' + budgetEff(a.node.sig) + ' ms x1 after the ratchet).\nAlready explored for this node or its siblings (do not repeat): ' + explored(a.node) + '\nPruned anywhere (do not repeat unless you remove the binding cost, and say how):\n' + prunedTxt() + '\nLibrary of checked sub-constructions (reuse by id):\n' + libTxt() + '\nIncumbents:\n' + incTxt() + '\n\nTask: return 1-3 children of this node. A child either fills one open step of the node with a concrete exact construction (possibly a new artefact type defined as a function of the reference artefacts of a block, and new open sub-holes), or replaces the decomposition with a different one for the same root (sig must stay a root signature). For each child give: (1) the mechanism, precisely enough for a checker to reproduce its counts; (2) exactness: Lean laws cited (PROVED), the obligations still open (UNKNOWN), and T.possible tests of every new signature through its new artefact (a False is a PROVED refutation); (3) counts on the captures with your own Python, per block and scaled to x1 (block-costs.tsv ratios or T.N aggregates); (4) a PRICED whole-body lower bound with unavoidable terms only, and an estimate, every step charged; (5) uncertainty (0 certain, 1 a factor-2 unknown, more if worse) and plausibility (your probability that a body of this shape exists within the effective budget, calibrated against the STOP record); (6) the cheapest falsifier; (7) novelty (new-operation, new-representation or recombination) and novelty_fact, the mathematical fact that makes the new operation or representation cheaper; (8) witness and next_action. If the node cannot be filled within budget under your prior, return a child with verdict prune and the bound that kills it: a justified STOP is a valuable result. Optionally write a Python reference body at INV/synth/W' + ww + '/' + a.node.id + '--' + a.prior.slug + '-ref.py that computes the new artefact on the captures and checks it against ground truth; give its path in reference_body.\nWrite INV/synth/W' + ww + '/' + a.node.id + '--' + a.prior.slug + '.md (node and prior; each child with mechanism, PROVED, PRICED with derivation, UNKNOWN, counterexamples, falsifier, verdict; scripts run and their outputs in brief; for each child its witness and next action). As soon as the file holds a completed hypothesis, CHECKPOINT IT LOCALLY (the one git action you are allowed: a local commit, never a push), and again when you finish: flock /home/user/scratch/pic/git.lock -c \'cd /home/user/mibz2 && git add -- research/explorations/paid-inversion-climb/synth/W' + ww + '/' + a.node.id + '--' + a.prior.slug + '* && git -c user.name="Louis Maddox" -c user.email="louismmx@gmail.com" commit -q -m "paid-inversion-climb: W' + ww + ' ' + a.node.id + ' ' + a.prior.slug + ' proposed" -- research/explorations/paid-inversion-climb/synth/W' + ww + '/' + a.node.id + '--' + a.prior.slug + '*\' (if git says nothing to commit, continue). Return the structured result: whole-body numbers in x1 ms.', { label: 'x:' + a.node.id + ':' + a.prior.slug, phase: 'Expand', schema: EXPAND }),
    (res, a) => (res && res.children && res.children.length)
      ? agent(CONTEXT + '\n\n' + RULES2 + '\n\nROLE: independent checker, wave ' + w + '. A worker under prior ' + a.prior.slug + ' proposed these children for node ' + a.node.id + ' (root ' + a.node.sig + ', effective budget ' + budgetEff(a.node.sig) + ' ms x1):\n' + JSON.stringify(res.children.map(c => ({ key: c.key, title: c.title, sig: c.sig, steps: (c.steps || []).map(cstep), lb_ms: c.lb_ms, est_ms: c.est_ms, uncertainty: c.uncertainty, plausibility: c.plausibility, complete: c.complete, proved: c.proved, priced: c.priced, unknown: c.unknown, new_types: c.new_types, reference_body: c.reference_body, falsifier: c.falsifier, novelty: c.novelty, novelty_fact: c.novelty_fact, witness: c.witness, next_action: c.next_action, verdict: c.verdict }))) + '\nWorker file: ' + res.file + '\n\nRefute or confirm each independently with your own code. (1) Reproduce the counts on the captures and recompute the lower bound and estimate from vocab/prices.md; a bound you cannot reproduce is not PRICED (lb_reproduced false; give your own lb). (2) Semantics: test new signatures with T.possible and the child artefact definitions; run any reference body against the captures ground truth; check that cited Lean laws exist and apply (grep file:line); look for a small counterexample (exhaustive small blocks, periodic or multi-cycle blocks, the primary row and LIMIT cut). (3) Look the mechanism up in map/stops-*.md and frontier/dead-ends.tsv: if it repeats a STOP without removing the binding cost, name the row in stop_match. (4) Charge hidden or free intermediates the worker missed. Prune when a PRICED lower bound exceeds the effective budget, when semantics are refuted, or when a STOP is repeated unchanged. Also judge novelty: set recombination true when a child only reorders, fuses or re-parameterises existing stages. Put your own reproduction command and its key output in witness. Write INV/synth/W' + ww + '/' + a.node.id + '--' + a.prior.slug + '--check.md. Then CHECKPOINT THIS HYPOTHESIS IMMEDIATELY (the one git action you are allowed: a local commit, never a push): flock /home/user/scratch/pic/git.lock -c \'cd /home/user/mibz2 && git add -- research/explorations/paid-inversion-climb/synth/W' + ww + '/' + a.node.id + '--' + a.prior.slug + '* && git -c user.name="Louis Maddox" -c user.email="louismmx@gmail.com" commit -q -m "paid-inversion-climb: W' + ww + ' ' + a.node.id + ' ' + a.prior.slug + ' checked" -- research/explorations/paid-inversion-climb/synth/W' + ww + '/' + a.node.id + '--' + a.prior.slug + '*\' (if git says nothing to commit, continue). Return one verdict per child, using each child key exactly.', { label: 'c:' + a.node.id + ':' + a.prior.slug, phase: 'Check', schema: CHECK }).then(v => ({ res, v, a }), e => ({ res, v: null, a }))
      : { res, v: null, a }
  )

  // merge, prune, dedupe
  const born = [], prunedNow = []
  let k = 0
  const hadSurvivor = {}
  for (const r of results.filter(Boolean)) {
    const res = r.res, v = r.v, a = r.a
    if (!res) continue
    const vm = {}
    if (v && v.verdicts) for (const x of v.verdicts) vm[x.key] = x
    for (const c of (res.children || [])) {
      const ver = vm[c.key]
      const sig = rootOf(c.sig) ? c.sig : a.node.sig
      const dk = sig + '|' + normKey(c.key)
      const id = 'W' + ww + '.' + (++k)
      if (S.seen_keys.includes(dk)) { prunedNow.push({ id, key: c.key, sig, reason: 'duplicate of an earlier key', file: res.file }); continue }
      S.seen_keys.push(dk)
      const lb = Math.max(c.lb_ms || 0, ver ? (ver.lb_ms || 0) : 0)
      const est = Math.max(c.est_ms || 0, ver ? (ver.est_ms || 0) : 0)
      const sem = ver ? ver.semantics : 'unknown'
      const pl = ver ? Math.min(c.plausibility == null ? 0.1 : c.plausibility, ver.plausibility == null ? 1 : ver.plausibility) : 0.5 * (c.plausibility || 0.1)
      const recomb = c.novelty === 'recombination' || (ver && ver.recombination)
      const pl2 = recomb ? pl * 0.3 : pl
      const be = budgetEff(sig)
      let reason = null
      if (c.verdict === 'prune') reason = 'worker: ' + cut(c.reason, 240)
      else if (ver && ver.prune) reason = 'checker: ' + cut(ver.reason, 240)
      else if (sem === 'refuted') reason = 'semantics refuted: ' + cut(ver.reason, 240)
      if (!reason && lb > be) reason = 'lower bound ' + lb + ' ms exceeds effective budget ' + be + ' ms'
      const node = { id, parent: a.node.id, sig, key: c.key, title: c.title, steps: c.steps, lb, est, uncertainty: c.uncertainty, plausibility: pl2, complete: !!c.complete, semantics: sem, status: reason ? 'pruned' : 'open', prior: a.prior.slug, novelty: recomb ? 'recombination' : c.novelty, novelty_fact: cut(c.novelty_fact, 240), witness: cut(c.witness, 300), check_witness: ver ? cut(ver.witness, 300) : '', next_action: cut(c.next_action, 240), effort: { expansions: 0, agents: 0 }, cpu: { lb_ms: lb, est_ms: est }, wall: null, file: res.file, check_file: v ? v.file : null, falsifier: c.falsifier, unknown: c.unknown, new_types: c.new_types, reference_body: c.reference_body, stop_match: ver ? ver.stop_match : '', reason: reason || cut(c.reason, 240) }
      if (reason) { prunedNow.push({ id, key: c.key, sig, reason, file: res.file, lb, est }); S.pruned.push({ id, key: c.key, sig, reason, file: res.file, check: v ? v.file : null, lb, est, prior: a.prior.slug }) }
      else { if (node.complete) node.status = 'complete'; S.nodes[id] = node; born.push(node); hadSurvivor[a.node.id] = true }
    }
  }
  for (const a of assignments) { const n = a.node; n.effort = n.effort || { expansions: 0, agents: 0 }; n.effort.expansions += 1; n.effort.agents += 2; if (!hadSurvivor[n.id]) n.plausibility = (n.plausibility || 0.05) * 0.7; if ((S.priors_used[n.id] || []).length >= 8 && !hadSurvivor[n.id]) n.status = 'exhausted' }
  S.effort_log = S.effort_log || []; S.effort_log.push({ wave: w, expansions: assignments.length, checks: results.filter(r => r && r.v).length })
  log('wave ' + w + ': ' + born.length + ' survivors, ' + prunedNow.length + ' pruned')

  // review
  phase('Review')
  const cands = born.slice().sort((a, b) => score(b) - score(a)).slice(0, 6)
  if (cands.length) {
    const RL = [
      { slug: 'cost', desc: 'hidden or free intermediates, per-visit bookkeeping, data-dependent branches and mispredictions, lost memory-level parallelism, first touch, RLE1, CRC, fallback, allocation; whether counts were scaled correctly from 16 capture blocks to x1; VM-to-i9 transfer' },
      { slug: 'exactness', desc: 'exactness on all blocks (periodic and multi-cycle blocks, the primary row, the LIMIT cut, short blocks, malformed input, the RLE1 interaction), the proof obligations, and whether cited Lean laws really apply to the construction as stated' },
    ]
    const revs = await parallel(RL.map(L => () => agent(CONTEXT + '\n\n' + RULES2 + '\n\nROLE: adversarial reviewer (' + L.slug + ': ' + L.desc + '), wave ' + w + '. Candidates that survived checking, best first:\n' + JSON.stringify(cands.map(cnode)) + '\nFor each, try hard to refute it through your lens, reading the worker and checker files. Restate a whole-body lower bound and estimate in x1 ms after your corrections, a plausibility, and survive true or false; default to survive false when a binding cost is unpriced and likely large. Write INV/synth/W' + ww + '/review-' + L.slug + '.md. Return one review per candidate id.', { label: 'review:' + L.slug + ':W' + ww, phase: 'Review', schema: REVIEW })))
    for (const n of cands) {
      const rs = revs.filter(Boolean).map(r => (r.reviews || []).find(x => x.id === n.id)).filter(Boolean)
      if (!rs.length) continue
      n.lb = Math.max(n.lb || 0, ...rs.map(x => x.lb_ms || 0)); n.est = Math.max(n.est || 0, ...rs.map(x => x.est_ms || 0))
      n.plausibility = Math.min(n.plausibility, ...rs.map(x => x.plausibility == null ? 1 : x.plausibility))
      n.reviews = rs.map(x => ({ survive: x.survive, reason: cut(x.reason, 240), hidden: (x.hidden_costs || []).slice(0, 4).map(h => cut(h, 120)) }))
      const refuted = rs.filter(x => !x.survive).length
      let reason = null
      if (refuted >= 2) reason = 'both reviewers refute: ' + rs.map(x => cut(x.reason, 140)).join(' / ')
      else if (n.lb > budgetEff(n.sig)) reason = 'reviewed lower bound ' + n.lb + ' exceeds effective budget ' + budgetEff(n.sig)
      if (reason) { n.status = 'pruned'; S.pruned.push({ id: n.id, key: n.key, sig: n.sig, reason, file: n.file, lb: n.lb, est: n.est, prior: n.prior }); delete S.nodes[n.id] }
      else if (refuted) n.plausibility *= 0.5
    }
  }

  // library, ratchet, finalists
  for (const n of Object.values(S.nodes)) {
    if (n.status !== 'complete') continue
    if (!(n.semantics === 'checked' || n.semantics === 'proved')) continue
    if (!n.reviews || !n.reviews.every(r => r.survive)) continue
    S.library[n.id] = { sig: n.sig, title: n.title, est: n.est, lb: n.lb, file: n.file }
    const inc = S.incumbents[n.sig]
    if (!inc || n.est < inc.est) S.incumbents[n.sig] = { id: n.id, est: n.est, lb: n.lb }
    const r = rootOf(n.sig)
    if (n.lb <= budgetEff(n.sig) && n.est <= 0.8 * r.budget) {
      if (!CALIBRATED) { n.status = 'finalist'; log('finalist ' + n.id + ' held: the price screen is not yet calibrated (no native build)') }
      else if (inFlight < 2) { log('finalist ' + n.id + ' to the lane'); launchLane(n, ww) }
      else n.status = 'finalist'
    }
  }

  // checkpoint
  phase('Checkpoint')
  S.wave = w
  const live = Object.values(S.nodes)
  const open = live.filter(n => n.status === 'open').sort((a, b) => score(b) - score(a))
  const summary = ['# Wave ' + w + ' summary', '', 'Selected: ' + top.map((n, i) => n.id + ' (' + n.sig + ', score ' + score(n).toFixed(2) + ', ' + alloc[i] + ' slots)').join('; '), '', '## Survivors', '', '| id | sig | key | lb | est | p | status | semantics | file |', '|---|---|---|---:|---:|---:|---|---|---|']
    .concat(born.map(n => '| ' + n.id + ' | ' + n.sig + ' | ' + cut(n.key, 50) + ' | ' + n.lb + ' | ' + n.est + ' | ' + (n.plausibility || 0).toFixed(3) + ' | ' + n.status + ' | ' + n.semantics + ' | ' + n.file + ' |'))
    .concat(['', '## Pruned this wave', ''], prunedNow.map(p => '- ' + p.id + ' ' + p.sig + ' ' + cut(p.key, 60) + ': ' + cut(p.reason, 300) + ' (' + p.file + ')'))
    .concat(['', '## Incumbents', '', incTxt(), '', '## Lanes', ''], Object.entries(S.lanes).map(([k, v]) => '- ' + k + ': ' + JSON.stringify(v))).join('\n') + '\n'
  const manifest = ['# Round R01 manifest (operation-level synthesis search)', '', 'Pins: decoder origin/master ' + S.pin + '; captures per ../../captures/MANIFEST.json; state ../../synth/state.json (wave ' + w + ').', 'Resume: launch the pic-synth workflow with args {state: <synth/state.json>, wave_start: ' + (w + 1) + ', waves: 3, slots: 16, max_nodes: 6}. Replay a node: read its file and check file; rerun any *-ref.py from /home/user/mibz2 with python3 <path>.', '',
    '## Completed (lane verdicts)', ''].concat(Object.entries(S.lanes).map(([k, v]) => '- ' + k + ': ' + (v.verdict || '') + ' ' + cut(v.reason, 200) + ' (' + (v.file || '') + ')'))
    .concat(['', '## Running and open (best score first)', ''], open.slice(0, 40).map(n => '- ' + n.id + ' [' + n.status + '] ' + n.sig + ' ' + cut(n.title, 90) + ' lb ' + n.lb + ' est ' + n.est + ' p ' + (n.plausibility || 0).toFixed(3) + ' priority ' + score(n).toFixed(2) + ' [' + (n.novelty || '') + '] next: ' + cut(n.next_action, 120) + ' witness: ' + cut(n.witness, 120) + ' (' + n.file + ')'))
    .concat(['', '## Complete, awaiting lane or review', ''], live.filter(n => n.status === 'complete' || n.status === 'lane' || n.status === 'finalist').map(n => '- ' + n.id + ' [' + n.status + '] ' + n.sig + ' ' + cut(n.title, 90) + ' lb ' + n.lb + ' est ' + n.est + ' (' + n.file + ')'))
    .concat(['', '## Rejected (' + S.pruned.length + ')', ''], S.pruned.map(p => '- ' + p.id + ' ' + p.sig + ' ' + cut(p.key, 60) + ': ' + cut(p.reason, 200) + ' (' + p.file + ')'))
    .concat(['', '## Untested roots', ''], S.roots.filter(r => !live.some(n => n.sig === r.sig) && !S.pruned.some(p => p.sig === r.sig)).map(r => '- ' + rootLine(r))).join('\n') + '\n'
  const ledger = prunedNow.map(p => '| W' + ww + ' | R01 | ' + p.id + ' | wave ' + w + ' | pruned | ' + cut(p.reason, 120).replace(/\|/g, '/') + ' | ' + p.file + ' |')
    .concat(born.map(n => '| W' + ww + ' | R01 | ' + n.id + ' | wave ' + w + ' | ' + n.status + ' | lb ' + n.lb + ' est ' + n.est + ' p ' + (n.plausibility || 0).toFixed(3) + ' | ' + n.file + ' |'))
  const stateTxt = ascii(JSON.stringify(S, null, 1)) + '\n'
  const h = hex(hashStr(stateTxt))
  const ck = await agent('ROLE: checkpoint writer for wave ' + w + ' of explore--paid-inversion-climb (internal worker; never run frontier.py claim/renew/release/brief/arrive/depart; never open PRs or dispatch workflows). Work in /home/user/mibz2. INV = research/explorations/paid-inversion-climb.\n1. Write INV/synth/state.json with EXACTLY the content between the STATE markers (keep the final newline). Then verify with: python3 -c "import sys;h=0x811c9dc5\nfor b in open(sys.argv[1],\'rb\').read(): h^=b; h=(h*0x01000193)&0xffffffff\nprint(\'%08x\'%h)" INV/synth/state.json  - it must print ' + h + '; if not, rewrite until it does (write it with a Python heredoc if the Write tool alters it).\n<<<STATE\n' + stateTxt + 'STATE>>>\n2. Write INV/synth/W' + ww + '/SUMMARY.md with exactly:\n<<<SUMMARY\n' + summary + 'SUMMARY>>>\n3. Write INV/rounds/R01/MANIFEST.md with exactly:\n<<<MANIFEST\n' + manifest + 'MANIFEST>>>\n4. Append these rows to the table in INV/LEDGER.md (append at the end of the file, one per line):\n' + ledger.join('\n') + '\n5. Hold the shared git lock for steps 5 and 6 (run them inside flock /home/user/scratch/pic/git.lock -c \'...\'). git -C /home/user/mibz2 add ' + INV + ' ; then commit only that path with author and committer Louis Maddox <louismmx@gmail.com>: git -C /home/user/mibz2 -c user.name="Louis Maddox" -c user.email="louismmx@gmail.com" commit -q -m "paid-inversion-climb: synthesis wave ' + w + ' checkpoint" (no trailers of any kind). If git reports nothing to commit, continue.\n6. Push the dev branch only: for i in 1 2 3 4; do git -C /home/user/mibz2 push -q origin claude/kind-davinci-g6kqat && break; sleep $((2**i)); done. If rejected because the remote has commits the local branch lacks: git fetch origin claude/kind-davinci-g6kqat && git merge --no-edit FETCH_HEAD, then push again. No PR, no other branch, no CI.\n7. Verify: git ls-remote origin refs/heads/claude/kind-davinci-g6kqat must equal git rev-parse HEAD; then fetch the branch into a fresh empty repository under /tmp/claude-0/s/467982003294/scratchpad/verify-W' + ww + ' and require that git ls-tree -r of ' + INV + ' is identical between local HEAD and FETCH_HEAD. Return commit sha, pushed, verified, files_remote (count of files under INV in the fetched tree), and a short note.', { label: 'ckpt:W' + ww, phase: 'Checkpoint', schema: CKPT })
  S.checkpoints.push({ wave: w, commit: ck ? ck.commit : null, verified: ck ? ck.verified : false })
  log('wave ' + w + ' checkpoint: ' + (ck ? (ck.commit + ' verified=' + ck.verified) : 'FAILED'))
}

if (lanes.length) { phase('Lane'); await Promise.all(lanes) }
const live = Object.values(S.nodes)
return {
  wave: S.wave, roots: S.roots.length, nodes: live.length, pruned: S.pruned.length,
  incumbents: S.incumbents, lanes: S.lanes, checkpoints: S.checkpoints,
  best_open: live.filter(n => n.status === 'open').sort((a, b) => score(b) - score(a)).slice(0, 12).map(n => ({ id: n.id, sig: n.sig, title: cut(n.title, 120), lb: n.lb, est: n.est, p: n.plausibility, score: Number(score(n).toFixed(2)), file: n.file })),
  complete: live.filter(n => ['complete', 'lane', 'lane-pass', 'lane-stop'].includes(n.status)).map(n => ({ id: n.id, sig: n.sig, title: cut(n.title, 120), lb: n.lb, est: n.est, status: n.status, lane: n.lane, file: n.file })),
  state_note: 'full state written by each wave checkpoint to ' + INV + '/synth/state.json',
}
