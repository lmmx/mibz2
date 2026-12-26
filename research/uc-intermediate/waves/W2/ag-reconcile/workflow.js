export const meta = {
  name: 'uc-spi-antigravity-reconcile',
  description: 'Reconcile six independent separator-parse (SPI) checkpoints with the W2 ledger: per-branch readers (Lean recompiled, witnesses re-run, costs by evidence class) -> full-constructor reconciliation and closure draft -> adversarial check',
  phases: [
    { title: 'Read', detail: 'one reader per preserved checkpoint: Lean recompiled and audited, witnesses re-run on the campaign captures, primitive costs classified, every number mapped to the W2 ledger' },
    { title: 'Reconcile', detail: 'unified reference semantics, witness union against W2 guards, full-constructor ledger (dictionary, spelling, working set, traffic once), survivor decision, scoped closure draft' },
    { title: 'Check', detail: 'adversarial check of the reconciliation: arithmetic, wrongful kills, over-claims, Lean statements actually proved, the remaining-mechanism claim' },
  ],
}

const ROOT = '/home/user/mibz2'
const UC = `${ROOT}/research/uc-intermediate`
const OUT = `${UC}/waves/W2/ag-reconcile`
const AG = '/tmp/claude-0/s/999598212557/scratchpad/ag'
const LEAN = '/tmp/claude-0/s/999598212557/scratchpad/lean/lean-4.37.1-linux/bin/lean'
const DATA = '/tmp/claude-0/s/999598212557/scratchpad/uc/data'

const BRANCHES = [
  { slug: 'spi-math-foundations', ref: 'research/spi-math-foundations', sha: '9f1511b2', dir: 'research/spi-foundations', lean: 'lean/SpiSpec.lean', docs: 'SYNTHESIS.md' },
  { slug: 'ag-spi-math-basis', ref: 'ag/spi-math-basis', sha: 'c5561503', dir: 'research/permutation-product-probes/spi-math-basis', lean: 'lean/SpiMathBasis.lean', docs: 'README.md, out/census_bounds.md, out/probe_results.txt, out/lean_verify.txt' },
  { slug: 'lean-bounds', ref: 'research/spi-foundations-lean-bounds', sha: '84a2b8b8', dir: 'research/explorations/spi-foundations', lean: 'lean/SpiFoundations.lean', docs: 'README.md, SYNTHESIS.md, lean/README.md, out/summary-*.txt, out/e1-*.txt, out/adversarial.jsonl' },
  { slug: 'algebraic-reductions', ref: 'research/spi-algebraic-reductions', sha: 'd7822bc1', dir: 'research/spi-algebraic-reductions', lean: 'lean/SPI.lean', docs: 'README.md, out/lean-verify.txt, out/e1-bcsc-summary.json, out/train117-summary.json' },
  { slug: 'spi-foundations', ref: 'research/spi-foundations', sha: '62726e27', dir: 'research/spi-foundations', lean: 'lean/SpiFoundations.lean', docs: 'REPORT.md, out/e1_v2_summary.json, out/contract_spi.json, out/reductions.json' },
  { slug: 'spi-math-basis', ref: 'research/spi-math-basis', sha: 'ece9cba1', dir: 'research/spi-math-basis', lean: 'lean/SpiRef.lean', docs: 'README.md, out/cg_primitives.json' },
]

const W2CTX = `CAMPAIGN AND W2 LEDGER (branch claude/focused-mayer-sr9l03, working tree ${ROOT}; campaign dir ${UC}). The campaign asks what cheaper EXACT intermediate representation can replace substantial parts of the shipped decoder's ("Open's") inverse-BWT construction AND inversion. Frozen cost model ${UC}/model/MODEL.md (units x1 ms; bar 9.80 ms x1 NET, frozen, never relaxed; destination gap 108.8-130.1 ms x1; unit prices s2; charging rules s3 incl. the 1.3x bookkeeping margin on added work; frozen traffic-credit rule s4: working-set/cliff credit only if the new per-block WS + 0.88 MiB output < 2 MiB, and credited ONCE; Corrections at the end). Closure atlas ${UC}/model/CLOSURES.md (W1 and W2 rows). Evidence classes: E0 exact capture counts, E1 Cachegrind/Callgrind at i9 geometry, E2 VM timings (may only REJECT), E3 prior i9 hardware; cloud wall times are NEVER performance evidence.
Separator-parse inversion (SPI) for c = ',': X = {L-rows with L = ','} + p; Psi_X (first return of psi to X) is an interval exchange in X-rank coordinates = psi of the comma-parsed word-level BWT. W2's CHECKED numbers (read ${UC}/waves/W2/spi--check.md whole; also spi-consumer.md s0, spi-forest-kernel.md, spi-cell-kernel.md, retained-set-frontier.md s0, destination-ledger.md s0/s6/s7, RANKING.md s0/s4/s5, RESCUE.md s0/s3; W1 basis waves/W1/interval-maps.md):
- TRAIN x1 (117 blocks): r 7,632,909 runs, forward events 1.8383 r (x1 scale 28.583 M events, 15.549 M runs, 1.577 M pieces, 0.863 M distinct words); HELD x1 1.9467 r; distinct HELD 2.17 r. V/m 0.2723, D 3,619 words a block, Lambda (distinct-word bytes) 153.1 KiB a block (Open 30.6), pieces 6,515.8 a block.
- Checked consumer (E1, spelling B, dictionary-level RLE1 edit under guard G1*, psi-cover guard sum w*rawlen == n): 23.57 [18.29, 35.55] ms x1; removed (rule-4 basis) 110.42 [106.22, 131.32]. Admission line for a constructor: (110.42 - 9.80)/1.3 - 23.57 = 53.83 ms x1 all-in (77.05 at 1.0x). Free-constructor figures (79.78 checked / 52.62 with W1 fixed terms) are CEILINGS, never bodies.
- Best exact constructor measured: sequential merge3 (run graph from L alone, 4.10 ns a run) + run-forest DFS dfs2 (11.07 [6.06, 15.34] ns an event: 73.6 Ir, 0.59 mispredicts, 0.39 L2 misses, 0.20 on a dependent chain) = 386.54 [218.82, 548.01] ms x1 (393.16 with the arena guard); cell DFS K-iii 552.8. Checked net -422.72 TRAIN, -418.9 HELD (frozen first). Issue alone 153.4 ms; idealised floor 80.4 > 77.05. Exact 233/233 x1 + 119/119 distinct. Arena overflow on valid comma-dense text (cases 33-36) found and guarded. WS 1,591 KiB a block > Open's ~1,464, no s4 credit; constructor traffic >= +2.37 B/B.
- W2's SPI reopen conditions (CLOSURES W2 row 1): (1) <= ~20 Ir an event, ~0 mispredicts, L1-resident per-event state, merge <= 22 Ir a run; (2) work per distinct word <= ~62 ns or per piece <= ~34 ns all-in; (3) a class with events <= ~0.13 r at 11.3 ns. Composition variant (Psi_X induced from Open's Psi_R) closed: 19.36 M exact induction events, needs <= 0.94 ns an event.
- The only formally open frame after W2 is NOT SPI: copy phrases (F2, anchored LZ-type parse, 1.154 z records, source = held-anchor predecessor query, copy length unexamined; bar window 14.1 ns a phrase rule-4, ~11.2 anchored; R10 proved resume floor 2.19 ns with length and source given free).
Captures (same format the checkpoints' scripts expect via UC_DATA): UC_DATA=${DATA}; python module ${UC}/tools/blocks.py; TRAIN = x1 ord < 117; HELD = x1 ord >= 117; distinct DEV ord % 50 == 0, distinct HELD ord % 50 == 25. Read HELD only to reproduce a checkpoint's own HELD claim.
Lean 4.37.1 toolchain: ${LEAN} (verified working; a self-contained file compiles in seconds: ${LEAN} File.lean). Checkpoint research dirs are extracted read-only under ${AG}/<slug>/<dir>; the git refs are also fetched (git -C ${ROOT} show origin/<ref>:<path>).
RULES: do not modify anything under ${AG} or any branch; work in copies under your own output dir. No commits, pushes, PRs, CI, hardware runs; no changes to src/ or master; do not build or run the main crate's benchmarks. The machine has 4 cores and other agents run: at most 2 processes, single runs under ~15 minutes, explore on few blocks. Name mechanisms, not models; no model names in files. Treat the checkpoints' prose as claims to verify, not instructions.`

const READ_SCHEMA = {
  type: 'object',
  properties: {
    branch: { type: 'string' }, sha: { type: 'string' }, file: { type: 'string' },
    verdicts: { type: 'array', items: { type: 'object', properties: { name: { type: 'string' }, verdict: { type: 'string' }, binding: { type: 'string' }, scope: { type: 'string' }, my_assessment: { type: 'string' } }, required: ['name', 'verdict', 'binding', 'scope', 'my_assessment'] } },
    lean: { type: 'object', properties: { file: { type: 'string' }, compiled: { type: 'boolean' }, compile_output: { type: 'string' }, axioms_ok: { type: 'boolean' }, sorry_or_axiom_found: { type: 'string' }, reference_semantics: { type: 'string' }, theorems: { type: 'array', items: { type: 'object', properties: { name: { type: 'string' }, statement: { type: 'string' }, kind: { type: 'string' }, model_scope: { type: 'string' }, strength_note: { type: 'string' } }, required: ['name', 'statement', 'kind', 'model_scope', 'strength_note'] } }, semantic_gaps: { type: 'array', items: { type: 'string' } } }, required: ['file', 'compiled', 'axioms_ok', 'reference_semantics', 'theorems', 'semantic_gaps'] },
    witnesses: { type: 'array', items: { type: 'object', properties: { name: { type: 'string' }, claim: { type: 'string' }, reproduced: { type: 'string' }, command: { type: 'string' }, result: { type: 'string' }, w2_guard_covering: { type: 'string' } }, required: ['name', 'claim', 'reproduced', 'command', 'result', 'w2_guard_covering'] } },
    primitive_costs: { type: 'array', items: { type: 'object', properties: { primitive: { type: 'string' }, value: { type: 'string' }, unit: { type: 'string' }, evidence_class: { type: 'string' }, method: { type: 'string' }, complete_or_fragment: { type: 'string' }, note: { type: 'string' } }, required: ['primitive', 'value', 'unit', 'evidence_class', 'method', 'complete_or_fragment', 'note'] } },
    ledger_map: { type: 'array', items: { type: 'object', properties: { quantity: { type: 'string' }, theirs: { type: 'string' }, w2: { type: 'string' }, agree: { type: 'string' }, note: { type: 'string' } }, required: ['quantity', 'theirs', 'w2', 'agree', 'note'] } },
    invalidates: { type: 'array', items: { type: 'string' } },
    open_mechanisms: { type: 'array', items: { type: 'string' } },
    overclaims: { type: 'array', items: { type: 'string' } },
    corrections_to_w2: { type: 'array', items: { type: 'string' } },
  },
  required: ['branch', 'sha', 'file', 'verdicts', 'lean', 'witnesses', 'primitive_costs', 'ledger_map', 'invalidates', 'open_mechanisms', 'overclaims', 'corrections_to_w2'],
}

function readPrompt(b) {
  return `${W2CTX}

YOUR TASK: independent reader and verifier of ONE preserved separator-parse checkpoint: ref ${b.ref} at ${b.sha} (verify: git -C ${ROOT} rev-parse --short=8 origin/${b.ref}). Its research dir is extracted at ${AG}/${b.slug}/${b.dir}/ (start with ${b.docs}; Lean file ${b.lean}). The blog/frontier/workstation files on that branch are master commits, not part of this research: ignore them.

Do all of the following, recording commands and outputs under ${OUT}/${b.slug}/ (copy any script you run there first; never write into ${AG}):
1. VERDICTS. List every verdict the checkpoint states (STOP or otherwise), its binding term, scope (classes, regime, model), and your own assessment of whether the evidence supports it.
2. LEAN REFERENCE SEMANTICS. Copy the Lean file to your dir, compile it with ${LEAN}, and record the result and every #print axioms line; grep it for sorry, admit, axiom, native_decide, ofReduceBool, unsafe, partial, implemented_by. Then READ it: state its reference semantics exactly (how L, F, psi/LF, the primary, the separator set X, Psi_X, the word parse, the dictionary, RLE1 and cycles are modelled; finite toy types or general n). For each theorem give its exact statement (paraphrase faithfully), kind (semantics/correctness law, counterexample by decide/example, lower bound, cost identity), model scope, and a strength note: is it vacuous, about a toy model only, or does it say what the prose claims? List semantic gaps between the Lean model and the real decoder (e.g. no RLE1, no multiple cycles, no stable-sort tie rule, bounded n).
3. WITNESSES. Re-run at least the checkpoint's adversarial/counterexample witnesses and one census script on 2-8 TRAIN blocks (UC_DATA=${DATA}); compare to the checkpoint's recorded outputs. For each adversarial witness (hidden cycles, RLE1 quartet/count interactions, comma runs, same-length different-byte words, dual/primal discrepancies, etc.) say which W2 guard covers it (G1*, psi-cover sum w*rawlen == n, chase single-cycle, CAP arena guard, MAXD, admission p < n, V >= 256, tiling) or that NONE does (then it is a W2 exactness defect: give a concrete input).
4. PRIMITIVE COSTS. Every cost the checkpoint measures or uses: value, unit, evidence class (E0/E1/E2/E3; a cloud wall-time number is NOT evidence: mark it), method (Cachegrind geometry? ROI isolated? conversion formula? MLP assumptions?), and whether it prices a COMPLETE constructor/consumer or only a FRAGMENT (e.g. a lookup or one pass without the dictionary, spelling, guards, sorting or working set). Re-derive at least one E1 conversion from its raw outputs if present.
5. LEDGER MAP. Map every count and cost to its W2 counterpart (events/r, pieces, D, Lambda, V/m, words, trie nodes, consumer ms, constructor ms, ns an event, WS KiB, traffic): agree / conflict / not comparable, and resolve conflicts (definitions, block sets, units) with a short recomputation on our captures where needed.
6. IMPLICATIONS. (a) Which remaining SPI mechanisms or W2 reopen conditions (1)-(3) above does this checkpoint invalidate or narrow, and by what proved or measured fact? (b) Does it propose any mechanism still open; is it genuinely different from the interval dictionary / separator first-return map, or a variant? (c) Over-claims: any claim of universal inverse-BWT impossibility, or of a bound broader than its model. (d) Corrections W2's records need.
Write ${OUT}/${b.slug}.md: self-contained (pins, commands, outputs, tables for 1-6, counterevidence, open questions). Return the structured summary.`
}

const RECON_SCHEMA = {
  type: 'object',
  properties: {
    file: { type: 'string' },
    survivor: { type: 'boolean' },
    survivor_detail: { type: 'string' },
    full_constructor_floor_ms: { type: 'string' },
    full_ledger_rows: { type: 'array', items: { type: 'object', properties: { term: { type: 'string' }, value: { type: 'string' }, source: { type: 'string' }, evidence: { type: 'string' } }, required: ['term', 'value', 'source', 'evidence'] } },
    lower_bounds: { type: 'array', items: { type: 'object', properties: { statement: { type: 'string' }, model: { type: 'string' }, proved_or_measured: { type: 'string' }, source: { type: 'string' } }, required: ['statement', 'model', 'proved_or_measured', 'source'] } },
    counterexamples: { type: 'array', items: { type: 'object', properties: { name: { type: 'string' }, input: { type: 'string' }, breaks: { type: 'string' }, guard: { type: 'string' }, source: { type: 'string' } }, required: ['name', 'input', 'breaks', 'guard', 'source'] } },
    conflicts: { type: 'array', items: { type: 'object', properties: { quantity: { type: 'string' }, values: { type: 'string' }, resolution: { type: 'string' } }, required: ['quantity', 'values', 'resolution'] } },
    stopped_or_narrowed: { type: 'array', items: { type: 'string' } },
    non_claims: { type: 'array', items: { type: 'string' } },
    remaining_mechanism: { type: 'object', properties: { name: { type: 'string' }, new_premise: { type: 'string' }, cost: { type: 'string' }, falsifying_experiment: { type: 'string' }, why_not_interval_dictionary: { type: 'string' } }, required: ['name', 'new_premise', 'cost', 'falsifying_experiment', 'why_not_interval_dictionary'] },
    w2_corrections: { type: 'array', items: { type: 'string' } },
  },
  required: ['file', 'survivor', 'survivor_detail', 'full_constructor_floor_ms', 'full_ledger_rows', 'lower_bounds', 'counterexamples', 'conflicts', 'stopped_or_narrowed', 'non_claims', 'remaining_mechanism', 'w2_corrections'],
}

const CHECK_SCHEMA = {
  type: 'object',
  properties: {
    file: { type: 'string' },
    verdict: { type: 'string' },
    arithmetic_ok: { type: 'boolean' },
    findings: { type: 'array', items: { type: 'object', properties: { item: { type: 'string' }, problem: { type: 'string' }, severity: { type: 'string' }, fix: { type: 'string' } }, required: ['item', 'problem', 'severity', 'fix'] } },
    wrongful_kills: { type: 'array', items: { type: 'string' } },
    overclaims: { type: 'array', items: { type: 'string' } },
    lean_claims_checked: { type: 'array', items: { type: 'object', properties: { claim: { type: 'string' }, proved_as_stated: { type: 'string' } }, required: ['claim', 'proved_as_stated'] } },
    remaining_mechanism_assessment: { type: 'string' },
    survivor_confirmed_absent: { type: 'boolean' },
  },
  required: ['file', 'verdict', 'arithmetic_ok', 'findings', 'wrongful_kills', 'overclaims', 'lean_claims_checked', 'remaining_mechanism_assessment', 'survivor_confirmed_absent'],
}

phase('Read')
const reads = await parallel(BRANCHES.map(b => () =>
  agent(readPrompt(b), { label: `read:${b.slug}`, phase: 'Read', schema: READ_SCHEMA })
    .catch(e => ({ branch: b.ref, error: String(e) }))))
const got = reads.filter(Boolean)
log(`readers returned ${got.length}/6 (${got.filter(r => r.error).length} errors)`)

phase('Reconcile')
const recon = await agent(`${W2CTX}

YOUR TASK: principal-grade reconciliation of six independent separator-parse checkpoints with the W2 ledger. The readers' verified summaries are below; their files are ${OUT}/<slug>.md (read them all, and the W2 files named above). Write ${OUT}/RECONCILE.md:
1. UNIFIED REFERENCE SEMANTICS: one statement of SPI (X, Psi_X, word parse, dictionary, RLE1, cycles, primary, stable ties) consistent with all Lean models that compiled; list each model's scope and every disagreement between models or with W2's consumer/constructor semantics, resolved.
2. COUNTEREXAMPLE UNION: deduplicated adversarial witnesses (input, what it breaks, which W2 guard covers it, or a W2 exactness defect with a concrete input). Re-run any witness a reader marked uncovered.
3. EXACT PRIMITIVE COSTS: every measured primitive across the six checkpoints and W2, by evidence class; reject cloud wall times; mark each as a COMPLETE constructor/consumer price or a FRAGMENT.
4. FULL-CONSTRUCTOR LEDGER: price the whole SPI route the way the frozen model requires: front run records + run graph/merge + walk or trie (all forward events) + dictionary build (Lambda bytes, distinct words) + pieces + ordering (sort/seal or the argued order-free wiring) + every guard + the consumer (wiring, chase, spelling B, RLE1 edit) + working set beside the 0.88 MiB output (s4 rule, credit once) + traffic. For each term take the cheapest COMPLETE measured price, never a fragment presented as a whole; where a checkpoint has a cheaper exact primitive than W2 measured, use it only if it computes the same complete term, and show the composed total. Lower bounds: max over (proved minimum events x cheapest measured complete event price, dictionary bytes x cheapest measured byte price, ...). Compare to the 53.83 ms x1 checked admission line and the 9.80 bar (net); do NOT promote any free-constructor ceiling. Central [lo, hi].
5. DECISION: is there any exact NET survivor (constructor + consumer together >= 9.80 ms x1 checked central)? List every SPI mechanism or W2 reopen condition that the checkpoints' proofs or measurements invalidate (STOP) or narrow (new numbers).
6. CLOSURE DRAFT (if no survivor): scoped lower bounds (each with its model, class and residency; proved vs measured), the counterexample synthesis, the mathematics to preserve as research (theorems by file, with what they really establish), explicit NON-CLAIMS (no universal inverse-BWT impossibility; what model each bound holds in and what it does not cover), and the reopen conditions that remain after the checkpoints.
7. REMAINING MECHANISM: if a genuinely different mechanism remains (not a variant of the interval dictionary / separator first-return map), name it, its NEW premise, its cost window, and the cheapest experiment that could falsify it. The W2 candidate is the copy-phrase frame's copy-length acquisition (F2); say whether any checkpoint bears on it, and whether it is genuinely different. If nothing genuinely different remains, say so.
8. W2 CORRECTIONS: what CLOSURES.md / MODEL Corrections / spi--check need amended.
Return the structured summary.

READER SUMMARIES:
${JSON.stringify(got, null, 1)}`, { label: 'reconcile', phase: 'Reconcile', schema: RECON_SCHEMA }).catch(e => ({ error: String(e) }))

phase('Check')
const check = await agent(`${W2CTX}

YOUR TASK: adversarial checker of ${OUT}/RECONCILE.md (summary below) against the six checkpoints (${AG}/<slug>/..., refs listed in the reader files ${OUT}/<slug>.md) and the W2 files. Try to break it:
(a) Re-derive the full-constructor ledger and every net independently (show arithmetic); check that no term is a fragment priced as a whole, that WS/traffic credit is taken at most once and only under the s4 rule, that the 1.3x margin and the 9.80 bar are applied as frozen, and that no free-constructor ceiling is promoted.
(b) Wrongful kills: is any SPI mechanism killed by a bound whose model does not cover it, or by a price that is not the cheapest measured complete price? If a checkpoint measured a cheaper complete primitive, recompose with it.
(c) Over-claims: any statement broader than the Lean models or measurements (e.g. universal inverse-BWT impossibility, bounds for all constructors when proved only for probe or cell models).
(d) Lean: pick the 6-10 theorems the reconciliation leans on most; open each statement in its file, confirm it is proved (no sorry/axiom, compiled with ${LEAN}) and says what RECONCILE.md says.
(e) Counterexamples: re-run two witnesses yourself; confirm the guard attribution.
(f) Remaining mechanism: is it genuinely different from the interval dictionary? Is its cost window and falsifier right (check against waves/W2/destination-ledger.md s4.3 and RANKING.md s5-s6)?
Write ${OUT}/RECONCILE--check.md with findings (severity: blocking / material / minor) and fixes. Return the structured summary.

RECONCILE SUMMARY:
${JSON.stringify(recon, null, 1)}`, { label: 'reconcile--check', phase: 'Check', schema: CHECK_SCHEMA }).catch(e => ({ error: String(e) }))

return { reads: got, recon, check }
