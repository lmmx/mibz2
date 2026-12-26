# W2 ag-reconcile: `research/spi-foundations` (62726e27) against the W2 SPI ledger

Independent reader and verifier of one preserved separator-parse (SPI) checkpoint. Everything below was re-run from
copies in `waves/W2/ag-reconcile/spi-foundations/` (commands in `spi-foundations/commands.sh`, outputs in
`spi-foundations/logs/` and `spi-foundations/out/`). Nothing under the read-only extraction was written. TRAIN only
(x1 ord < 117); no HELD block was read; the checkpoint makes no HELD claim.

## 0. Result

- **The checkpoint's STOP stands, but on measurement, not on mathematics.** Its Lean file compiles cleanly (exit 0,
  standard axioms only, no `sorry`), but proves no cost or event bound beyond a generic pigeonhole count. Its STOP
  rests on two things:
  - an E1 measurement of a chain-contracted run-graph walk (a W2 B2-type body);
  - assumed-price "floors".
- **I reproduced every E0 and E1 number I re-ran.**
  - Census, reductions, the 24-block contraction and contract_spi match their JSON field for field.
  - Cachegrind Ir is exact and misses are within 1.5%. Their conversion reproduces: 686.29 against 686.10 ms x1.
- **Their conversion prices every cache level one level too low.** An L1 miss that hits L2 is free, an L3 hit is
  priced at the L2 price (1.33 ns), and a DRAM miss at the L3 price (4.45 ns).
  - Re-priced with spi--check's level mapping, the same counts give **1,138-1,345 ms x1**: 2.9-3.5x W2's B1 (386.5).
  - The body is also a **fragment**:
    - it writes one dictionary entry per piece (1.805x D entries, 1.589x Lambda), not the checked consumer's
      deduplicated dictionary;
    - it has no guards and panics on a word longer than 64 KiB;
    - its working set is about 2.7 MiB in the walk phase alone (3.6 MiB with the output), so no s4 credit applies;
    - its traffic is >= 7.5 B/B.
- **The idealised floors (58.73 and 62.29 ms x1) are not lower bounds.** They assume three prices: 1.10 ns a hop,
  2.0 ns a contracted event and the 22-Ir merge.
  - At W2's own condition-(1) event price (~1.02 ns), the out_deg == 1 core would come to ~49.6 ms, below the 53.83
    line.
  - The core is closed instead by W2 B2's accepted argument and by the measured contracted-event cost (27.5 ns).
- **No W2 exactness defect was found.**
  - Every Lean witness is n <= 40, so it lands on W2's admission or V >= 256 gates. Their content is covered at
    scale by spi--check cases 1-36.
  - My two scaled wrap-word witnesses (V = 9,003) are exact through W2's guarded constructor (fk2) and the checked
    consumer (ck).
- **Effect on W2's reopen conditions.**
  - **(3) is unreachable for separator classes.** RSF N1 gives E_fwd >= r for every retained set X; the checkpoint's
    Lean lemma formalises the counting step; the census shows E_lit = 0 for ',', ':', ',:' and '"'.
  - **(1) is narrowed.** Contraction changes the per-unit target only from 1.02 to 1.17-1.25 ns, while it raises the
    measured unit costs.
  - **(2) is narrowed.** 82% of distinct words are singletons, and their unique tails are 48% of forward events.
- **The checkpoint's one "clue" for future work is not a new mechanism.** That clue is a hybrid that handles cold
  singleton words directly.
  - Pruning the walk at unique prefixes still leaves 0.965 r events. Even with the tails free, these need <= 1.94 ns
    an event against a measured 11.07.
  - The tails then need another decoder. Keeping Open's constructor for them is the closed composition row.
- **Corrections for W2's records.**
  - The prose claim "every word's origins form one X-rank interval" (spi-forest-kernel s2; W1 interval-maps I1/6) is
    false for the wrap word. Exactness is unaffected.
  - Reopen condition (3) should be retired or restated.
  - B2 can cite this independent E1 measurement.

## 1. Pins and inputs

- Ref `origin/research/spi-foundations` = `62726e27d80e2ac4ba4f4d63f4e9dda7506b72f2`
  (`git rev-parse --short=8` -> `62726e27`). Only one commit touches the research dir: "research(spi): Lean 4
  foundations, structural reductions, lower bounds, and E1 refutation". The extraction is byte-identical to git
  (sha256 checked on REPORT.md, the Lean file, census_structure.py and e1_v2_summary.json).
- sha256 of the checkpoint files (extraction = git):

  | file (under `research/spi-foundations/`) | sha256 |
  |---|---|
  | REPORT.md | 2f626b812140de633a4b29c643d333c99a57fe010d5d71dacc4ecf0574fc4ca4 |
  | lean/SpiFoundations.lean | 44cf20f48143e43d8cf12457af4cf67e2c337b7c8403dd3ca37d3d1d0da0e5d4 |
  | scripts/census_structure.py | 8a63200c1534d722afe3199af8382c9441028df9164726bf1cc5799b5be36eb8 |
  | scripts/check_bounds_24.py | ef4e2df8a5d44cdad6c0400b31423bf3fb8b4e0b4dc880a8cc8dace5ec944c89 |
  | scripts/contract_spi.py | 1ea988b98a5ce674b2f2c0f0c79119817d8b4c806f277716597c03c6c474d9ea |
  | scripts/test_reductions.py | 69becb678e0f575b76e9872ea9e3788aaddd1b2e4d9917257dba78d82eecaff7 |
  | rs/src/main.rs | 412d5615b3332ffcd202293ad104966713b814b5ca1e88cda5833e76fb08b411 |
  | rs/Cargo.toml | fdd0263f1251ab54e369400088d6b47c658c3f46a04824b5b3afabe7fa7722ef |
  | out/bounds_24.json | bea6ae964e1e804b1a0aada16d85ba641cfe3eb025a8417d6007cf7702784ae9 |
  | out/census_structure.json | 40bc0d3639965827c53a0fca0480d7768f7a9f698e6086efec21425a143b7d61 |
  | out/contract_spi.json | a5f936e053da8cf7ec4671aa17fb82505c89a0e0fa660bc8d073fff1ff82e695 |
  | out/e1_v2_summary.json | 70b54e905ab068756a0e9c65c6bb631ba9a1f20a0a44c077b3ac61fad27d9b42 |
  | out/reductions.json | 2d71c88d05b70b82e44f132c210ee2e1be923278078a27aa50b1e7084034616d |

  The cachegrind raw outputs were gitignored (`out/cg/*.out`); I regenerated them.
- W2 basis: branch `claude/focused-mayer-sr9l03` at `31f5a92d` (W2 complete); the checkpoint built on W2 interim
  `af460534`. Every W2 number it quotes equals the W2-complete value.
- Tools: Lean 4.37.1 (commit 6be762c4); valgrind cachegrind; cargo release builds in scratch target dirs. W2's fk2/ck
  binaries were run (read-only) only on my synthetic blocks.

## 2. Verdicts the checkpoint states

| # | verdict (checkpoint) | binding term | scope | my assessment |
|---|---|---|---|---|
| V0 | **STOP** for SPI "as a standalone native-lane constructor" ("independent mathematical refutation + checked foundation") | no constructor <= 53.83 ms x1 checked all-in | c = ',' (census also ':', ',:', '"'); x1 TRAIN 24- and 8-block samples; frozen MODEL; W2 consumer 23.57 | **Supported as an economic STOP; "mathematical refutation" over-claims.** No Lean theorem prices anything. The STOP comes from V2's measurement plus W2's own checked B1/K-iii |
| V1 | Reduction A (X-absorbing interval doubling, B_{2d} = B_d o B_d): **STOP** | sum of active pieces 6.89-7.31 r = 107-114 M x1, at >= 1.0 ns a piece >= 107 ms > 77.05 | 3 TRAIN blocks (0, 37, 90); a piece-list representation | **Supported.** E0 reproduced exactly. 1.0 ns a composed piece is generous, so it is robust for any representation that writes each round's pieces. A variant of W2 B2 pointer doubling and W1 fast-forward |
| V2 | Reduction B, 1->1 chain contraction, measured: **STOP**, 686.10 ms x1, net -599.25 (1.0x) / -812.15 (checked) | merge 214.0 + chase 157.2 + DFS 308.6 + fixed 6.35 | 24 TRAIN blocks ord 0, 5, ..., 115; Cachegrind at i9 geometry | **Supported and understated.** Counts reproduce; the conversion is one level low, and spi--check's mapping gives 1,138-1,345 ms (s5). It prices a fragment (no dedupe, no guards) |
| V3 | Reduction B "idealised fantasy floor" 62.29 ms: "**STOP (< 9.80)**", checked net -1.20 | assumed: 22-Ir merge (17.51) + 1.10 ns a hop + 2.0 ns a contracted event + fixed 6.35 + guard 0.83 | same | **Not a bound.** The STOP rests on assumed prices: the floor sits 8.46 ms above the 53.83 line (checked net -1.20 against 9.80). Break-even is 1.25 ns a contracted event (1.17 a unit if hops cost the same). It also omits in-degree tracking, which 1->1 classification needs and the 22-Ir merge excludes; dedupe; and chain strings |
| V4 | Reduction C (out_deg == 1 core) floor 58.73 ms: "**STOP (< 9.80)**", checked net +3.43 | same assumed prices, 14.03 M hops + 9.30 M core events | same | **Not established by the checkpoint.** It was never measured in E1. The floor sits 4.90 ms above the 53.83 line; break-even 1.47 ns a core event. At W2's condition-(1) price (~1.02 ns) the arithmetic gives ~49.6 ms < 53.83. Closed instead by W2 B2 (memoised jumps: sharing 1.162, +0.096 r accesses) and by the measured 27.5 ns contracted event (V2) |
| V5 | Reduction D (deg-1 state elimination): STOP, qualitative ("exceeds the merge floor before DFS begins") | 1.09-1.13 r random splices (3 blocks) | b000, b037, b090 | **Plausible, unpriced.** No price is given. My arithmetic: with a free DFS, the splices must cost <= 1.70 ns each (29.14 ms / 17.1 M). One random RMW at the L2 gather price (1.33) plus a survivor walk at 1 ns an event already lands within a few ms of 53.83. So the STOP is a judgement, closed by the family's measured random-operation prices (>= 4 ns), not by a floor |
| V6 | "Checked Lean 4 formalization", "tight event lower bounds", "12/12 witnesses passing" | - | toy n <= 40; generic lemmas | **Compiles; content weak** (s3). "Tight" is false: the bound r is 1.84x below the measured 1.838 r. The 12 witnesses pass |
| V7 | Reopen: all-in constructor <= 53.83 checked (front, merge and degrees, exact word bytes, guards, fallback) with WS + 0.88 MiB <= 2 MiB; "singleton split" named as the sharpest clue | 53.83 / s4 | - | **The line and the full-constructor framing agree with W2 and are stricter on completeness (good).** The singleton clue is refuted as an escape in s7(b) |
| V8 | Census statements: "p_psi == r exactly", "next_in_X and origin_contig contribute literally zero", "wc == D" | E0 | 8 TRAIN blocks | **True on the corpus, not laws.** p_psi < r is possible (T = "abc"), and the wrap word can split a word's interval (s4.3) |

## 3. Lean reference semantics (`lean/SpiFoundations.lean`, 659 lines, stdlib only)

### 3.1 Compile, axioms, forbidden constructs

`lean SpiFoundations.lean` (Lean 4.37.1): **exit 0** in 1.5 s, no errors, no warnings. Output (`logs/lean_compile.log`):

```
"json_comma: n=25 p=23 V=4 pieces=4 D=4 Q_runs=2 ok=true exact=true reason=ok"
"prose_space: n=40 p=37 V=10 pieces=9 D=9 Q_runs=3 ok=true exact=true reason=ok"
"absent_sep: n=6 p=3 V=1 pieces=1 D=1 Q_runs=1 ok=true exact=true reason=ok"
"all_sep: n=6 p=0 V=6 pieces=0 D=0 Q_runs=1 ok=false exact=false reason=non_single_cycle"
"single_byte: n=1 p=0 V=1 pieces=1 D=1 Q_runs=1 ok=true exact=true reason=ok"
"binary_arb: n=10 p=1 V=4 pieces=4 D=4 Q_runs=2 ok=true exact=true reason=ok"
"wrap_p_check: n=7 p=2 V=3 pieces=2 D=2 Q_runs=2 ok=true exact=true reason=ok"
"g1_star_witness: true"
"empty: n=0 p=0 refNone=true spiOk=false decNone=true reason=empty_block"
"p_oob: n=3 p=3 refNone=true spiOk=false decNone=true reason=invalid_primary"
"periodic_multi_cycle: n=4 p=0 refNone=true spiOk=false decNone=true reason=non_single_cycle"
"wrap_proper_prefix: n=7 p=4 V=3 pieces=2 D=2 Q_runs=2 ok=true exact=true reason=ok"
"wrap_prefix_is_proper: true"
'SpiFoundations.decodeByReturns_eq_walkLabels' depends on axioms: [propext, Classical.choice, Quot.sound]
'SpiFoundations.qPrime_runs_le_three' depends on axioms: [propext, Classical.choice, Quot.sound]
'SpiFoundations.lf_strict_mono_on_sep' does not depend on any axioms
'SpiFoundations.lexLt_append_of_prefix_free' depends on axioms: [propext]
'SpiFoundations.prefix_free_of_endsWithUniqueSep' depends on axioms: [propext, Classical.choice]
'SpiFoundations.cell_refinement_lower_bound' depends on axioms: [Classical.choice]
'SpiFoundations.distinct_L_distinct_T_of_perm' depends on axioms: [propext, Classical.choice, Quot.sound]
```

The extra prints (`lean/SpiFoundations_extra_axioms.lean`) give:
- `flip_nonsep_run_changes_L`: none;
- `firstReturnFrom_spec`: [propext, Classical.choice, Quot.sound];
- `walkLabels_add`: [propext].

All axioms are standard. The REPORT's table lists `lexLt_append_of_prefix_free` as "propext (Classical.choice)"; it is
[propext] only. The grep for `sorry|admit|axiom|native_decide|ofReduceBool|unsafe|partial|implemented_by` hits only
the comment on line 650 and the `#print axioms` lines. `decodeByReturns` uses `termination_by` (well-founded), not
`partial`. The `#eval` witnesses run compiled code and are tests, not proofs.

### 3.2 What the model is

- **State space.** Rows are `Nat` indices into an `Array UInt8` L of any length n. The theorems are generic (any type
  α, any `Fin n`, any lists). The executable witnesses are toys (n <= 40).
- **psi / LF.** `buildPsiLf` is a stable counting sort of L over 0..255. `psi[k]` is the L-row whose byte is the k-th
  in F order, so `L[psi[k]] = F[k]`, and `lf` is its inverse. That is the bzip2 tie rule for LF (equal bytes keep L
  order). `bwtEncode` (witnesses only) sorts rotations with ties broken by index.
- **Primary.** p is a row index. `refInvertBwt` and `extractSpi` refuse n = 0 and p >= n.
- **Reference decode.** `refInvertBwt` walks n steps of psi from p, emitting `lab i = L[psi[i]] = F[i]`. It returns
  `none` unless the walk returns to p after **exactly n** steps, so it requires a **single cycle**.
- **Separator set and Psi_X.**
  - `inX i := i == p || sep (L[i])`, for any byte predicate `sep`.
  - Psi_X is computed per X row by `firstReturnFrom`, a first return with fuel n under psi, recording the word.
  - X-rank is the order of X rows in row order.
- **Word parse and dictionary.**
  - The word of an X row is the label sequence until the next X row.
  - The dictionary deduplicates words by linear search (toy cost, semantics only).
  - Pieces are maximal X-rank runs with image +1 and equal word id: (domStart, imgStart, width, wordId).
- **Consumer.** `decodeSpi` checks, in order:
  - tiling (domStart == expect, width > 0, imgStart + width <= V, wordId < D);
  - the cover guard sum width x |word| == n;
  - that the tour from root returns after exactly V steps.

  These are W2's tiling, psi-cover and chase single-cycle guards.
- **RLE1** is not modelled. Bytes are BWT symbols. `hasFourEqualBytes` is a standalone list predicate evaluated on one
  literal list.
- **Multiple cycles.** Refused by both the reference and the extractor (`non_single_cycle`). There is no
  wrap-on-p's-cycle semantics (s3.5, C1).

### 3.3 Theorems

| theorem | exact statement (faithful paraphrase) | kind | model scope | strength note |
|---|---|---|---|---|
| `iter_add`, `walkLabels_length`, `walkLabels_add` | iterate and walk composition lemmas | semantics (auxiliary) | generic | standard |
| `firstReturnLoop_spec`, `firstReturnFrom_spec` | if the bounded first-return search from x succeeds with (len, dst, word), then 0 < len <= fuel, S dst, f^len x = dst, and word = the walk labels for len steps from x | correctness law | any α, f, lab, S | sound, useful |
| `decodeByReturns_eq_walkLabels` | if decoding rem bytes by repeated first returns to S **succeeds**, the output equals `walkLabels f lab rem x` | correctness law (first-return decomposition) | any α, f, lab, S | The real SPI law, but **soundness-given-success only**. It is **not connected to `extractSpi`/`decodeSpi`**: pieces, word ids, dedupe and the cover/cycle guards are never proved to implement it |
| `qPrime_runs_le_three` | a list `before ++ [b] ++ after` with every byte of before and after equal to c has <= 3 maximal runs | list combinatorics | lists | **Trivial.** The BWT content (L on X_c is c except at p) holds by definition of X_c and is not proved. It says nothing about the word-level BWT runs that matter (r(L_X) = 0.10 r) |
| `lf_strict_mono_on_sep` | given `IsStableLf` (i < j, L i = L j -> lf i < lf j) and L i = L j = c, then lf i < lf j | restatement of the hypothesis (one-line proof) | abstract L, lf | **Vacuous as stated.** "Into the contiguous F-bucket Y_c" (docstring) is not proved, nor that `buildPsiLf` satisfies `IsStableLf` |
| `lexLt_append_of_prefix_free` | if neither u nor v is a prefix of the other and u <lex v, then u ++ s <lex v ++ t | order lemma | lists | correct, general |
| `prefix_free_of_endsWithUniqueSep` | if u, v both end with their only sep byte and u is a prefix of v, then u = v | order lemma | lists | Correct. It excludes the wrap word (the tail before p, not separator-terminated). The prose "every distinct word forms one contiguous interval" is **not formalised and is false** for that word (s4.3) |
| `cell_refinement_lower_bound` | for `pieceOf : Fin n -> Fin r` surjective and `cellOf` refining it, there is an injective map Fin r -> image(cellOf), so #cells >= r | counting lower bound | any finite partition | **Correct pigeonhole, generic.** Instantiated with pieceOf = destination L-run of each row (r classes, surjective), it gives W2's RSF N1, E_fwd >= r for every X. **Not tight:** measured E_fwd is 1.838 r. E_bwd >= N_frag is claimed in prose and not formalised |
| `distinct_L_distinct_T_of_perm` | if L1, L2 differ in some byte count and Ti is a permutation of Li, then T1 != T2 | trivial lemma | lists | It does not prove "Omega(r) reads" (no model of computation or adversary), and it is economically irrelevant (a sequential run read costs ~0.2-0.5 ns) |
| `flip_nonsep_run_changes_L` ("Theorem 7") | if L1[pos] != L2[pos] then L1 != L2 | trivial | lists | **The docstring claims p_psi = r. The statement proves nothing of the sort, and p_psi = r is false in general** (C2) |

### 3.4 Semantic gaps between the Lean model and the real decoder

1. **No RLE1.** No quartet/count semantics; G1* is a predicate on one literal list. The real guard is an interval test
   on comma-word pieces (spi-consumer s3.1).
2. **Single cycle only.** Valid periodic blocks are refused by the reference itself (C1: L = "bbaa", p = 0 = bwt("abab")
   decodes to "abab" under bzip2 semantics; `refInvertBwt` returns none). W2's reference wraps on p's cycle (spi--check
   s6.1). The "exact" column is relative to a narrower reference.
3. **No end-to-end SPI correctness proof.** `extractSpi`/`decodeSpi` are tested on 12 toys, not proved against
   `decodeByReturns`. Sufficiency of the cover + single-cycle guards (sum of return times = size of the cycles meeting
   X) is not proved.
4. **Toy sizes.** n <= 40, V <= 10. No witness reaches W2's V >= 256 gate, the 900,000-row block cap, MAXD, CAP or
   20-bit packing.
5. **No run graph, cells, trie, chain contraction, doubling or cost model.** No theorem bears on the costs or on the
   STOP verdicts.
6. **The stable tie rule** is modelled correctly for LF (counting sort), but the rotation order of `bwtEncode` is used
   only to make witnesses.
7. **No CRC, no fallback path** ("falls back to Open's route" is prose; Open is not modelled).

### 3.5 Counterexamples run on the checkpoint's own executable (`lean/SpiFoundations_reconcile_cex.lean`)

The file is the checkpoint file unchanged plus three appended `#eval`s. Exit 0 (`logs/lean_cex.log`):

```
"C1 periodic: bwt(abab)=[98, 98, 97, 97] p=0 walk=[97, 98, 97, 98] refInvertBwt_isNone=true"
"C2 p_psi<r: L=[99, 97, 98] p=0 r=3 p_psi=2"
"C3 wrap-in-interval: ok=true V=7 dict=[ab,, a, b,, c,, d,, e,] pieces(dom,img,w,word)=[(0, (4, (1, 0))), (1, (3, (1, 1))), (2, (6, (1, 0))), ...] decode_exact=true"
```

- **C1**: the reference rejects a valid bzip2 block.
- **C2**: p_psi < r. Within a byte bucket, pieces equal that byte's L-runs, and each of the <= 255 bucket boundaries
  can merge once, so p_psi >= r - 255 in general.
- **C3**: in T = "b,d,ab,c,ab,e,a" the word "ab," holds X-ranks {0, 2}, with the wrap word "a" at rank 1 between them.

## 4. Witnesses

### 4.1 Re-runs against the recorded outputs (TRAIN, UC_DATA captures)

| script / binary | blocks | compared with | result |
|---|---|---|---|
| `census_structure.py` | 0 37 90 110 | `out/census_structure.json` | **16 rows, 656 fields, 0 differences** (`logs/census_compare.log`) |
| `test_reductions.py` | 0 37 90 + prose fixture | `out/reductions.json` | **identical** |
| `check_bounds_24.py` | 24 blocks ord 0, 5, ..., 115 | `out/bounds_24.json` | **24 blocks, 0 differences**; all 24 exact; dfs_ev_uncontr/r 1.8294 |
| `contract_spi.py` | 0 90 | `out/contract_spi.json` | **0 differences** |
| `spi-contract-e1` (Rust, pristine copy) | 0 37 73 90 | contract_spi.json hops/ev | identical hops and events; exact=true |
| Cachegrind, 24 blocks, both LL geometries | 24 | `out/e1_v2_summary.json` | Ir and Bcm exact; D1/L2/L3 within 0.1-1.5% (layout/ASLR noise) |
| Lean `#eval` witnesses | 12 | REPORT s1 table | all 12 match |

**One recorded output is wrong: the prose-fixture table** (REPORT s1, `test_prose_fixture`).
- It maps X rows to text positions through the inverse of the rotation order instead of the order itself
  (`t_X = inv_sa[xr]`). So its p_psi_X, D and Lambda columns are wrong.
- The tell is that Lambda must equal n when D = V: absent separator 3,395 and 'z' 12,600 against n = 12,745.
- Corrected (`tools/prose_fixed.py`, `logs/prose_fixed.log`):

  | sep | p_psi_X | D | Lambda |
  |---|---|---|---|
  | ' ' | 1,928 (recorded 1,834) | 1,009 (1,692) | 7,864 (12,002) |
  | ',' | 222 | 222 | 12,727 (12,644) |
  | '.' | 236 (231) | 238 | 12,716 (12,560) |
  | 'z' | 4 (3) | - | 12,745 |
  | '\0' | - | - | 12,745 (3,395) |

- V, Q_runs and the doubling columns are correct. Nothing priced depends on this table.

### 4.2 The checkpoint's adversarial witnesses, and which W2 guard covers each

| witness (checkpoint) | content | W2 guard / coverage | defect? |
|---|---|---|---|
| 1 json_comma (n 25) | valid ',' text | V >= 256 refuses toys; at scale, the corpus (233/233 + 119/119 exact) | no |
| 2 prose_space (n 40) | non-JSON, ' ' class, wrap at p | W2 SPI is c = ',' only; the wrap is p_split in dfs2 plus spi--check cases 10/11 | no |
| 3 absent_sep | V = 1 | V >= 256 (spi--check case 6) | no |
| 4 all_sep ",,,,,," | psi = identity, 6 cycles | G1* (case 4), chase single-cycle, psi-cover | no |
| 5 single_byte | n = 1 | V >= 256 (case 13) | no |
| 6 binary_arb | arbitrary bytes | V >= 256; at scale, case 20 (uniform random, exact) | no |
| 7 wrap_p_check, 12 wrap_proper_prefix | wrap word, a proper prefix of another word | V >= 256 on toys; at scale **my cases 101/102 are exact through fk2 + ck** (s4.3) | no |
| 8 g1_star_witness | 4 equal bytes + count (predicate only) | G1* (cases 4, 15) | no |
| 9 empty | n = 0 | admission n in 1..=900,000 | no |
| 10 p_oob | p = n | admission p < n (case 12; shown load-bearing) | no |
| 11 periodic_multi_cycle | 2 cycles | chase single-cycle (case 1); psi-cover for cycles missing X | no |
| census b090 primal/dual | p_psi_X 11,687 vs p_psi_Y 11,699 (L[p] != ',' breaks the X/Y order at one row) | no guard needed: W2 works in X-rank coordinates and validates by tiling + cover + chase | no |
| C1 (mine) | valid periodic block that the Lean reference refuses | W2: consumer chase refusal, then Open (which decodes it) | no (Lean gap only) |
| C2 (mine) | p_psi < r | nothing in W2 assumes p_psi = r (cells lie in one destination run, so N1 is exactly >= r) | no |

### 4.3 Scaled witnesses I added (`tools/adv_synth.py`, `out/adv-w2-fk2.jsonl`, `logs/adv-ckpt-proto.log`)

| case | input | wrap row | W2 fk2 constructor | W2 ck consumer | checkpoint prototype |
|---|---|---|---|---|---|
| 101 | 38,478 B valid single-cycle text, V 9,003, D 327; the wrap word "a" is a proper prefix of the frequent "ab,", and T starts "b,m," | X-rank 476, **between two "ab," rows** (word-id runs 328 = D + 1) | ok; words 327 (dedupe correct); own_exact; checked = unchecked bytes | **exact** | exact (but 8,941 dictionary entries for 327 words) |
| 102 | same shape, wrap "ab" inside "abc," | inside the "abc," interval (332 = D + 1) | ok; words 331 | **exact** | exact (8,946 entries for 331 words) |
| 103 | valid 82,691 B block, one 70,000 B word | - | refuse: MAXD | - | **panic**: `range end index 65541 out of range for slice of length 65536` (path_buf). A safe abort with no refusal or fallback path |

These refute "every distinct word occupies one contiguous X-rank interval". The claim is in the checkpoint's s1, W2
spi-forest-kernel s2 and W1 interval-maps I1/6. It fails on valid blocks with V >= 256. W2's exactness is
unaffected: dfs2's p_split and its trie grouping produce correct pieces and a correct deduplicated dictionary.

## 5. Primitive costs used or measured by the checkpoint

E-classes follow MODEL. No cloud wall time is used anywhere in the checkpoint.

| primitive | value | unit | class | method | complete or fragment | note |
|---|---|---|---|---|---|---|
| removed (rule-4 basis) | 110.42 | ms x1 | E1 (W2) | quoted from spi-consumer | complete | agrees |
| checked consumer | 23.57 | ms x1 | E1 (W2) | quoted | complete consumer | agrees |
| admission / 1.0x budgets | 53.83 / 77.05 | ms x1 | arithmetic | (110.42 - 9.80)/1.3 - 23.57; 110.42 - 23.57 - 9.80 | - | re-derived, agrees |
| free-constructor ceiling | 79.78 | ms x1 | arithmetic | 110.42 - 1.3 x 23.57 | **ceiling only** (labelled so) | agrees; not promoted |
| W1 consumer "~49" in the W1 row | ~49 | ms x1 | - | equals 110.42 - 61.4, not W1's consumer (31.50) | - | **mislabel** (minor) |
| W2 B1 / K-iii | 393.16 / 552.80 | ms x1 | E1 (W2) | quoted | complete (W2) | agrees; nets re-derived |
| `merge_packed` | 13.764 ns a run, 214.01 | ms x1 | E1 | Cachegrind I1/D1 32 KiB 8-way, LL 256 KiB 4-way and 2 MiB 16-way, 24 TRAIN blocks, ROI = function; x1 = per-run x 15.549 M | fragment (no front emission) | Mine: Ir 167.34, Bcm 0.4722, D1 1.8232, L2 1.5251, L3 0.3738, L3w 0.4629. **In-degree is not the main L2 cost** (line split): `ln[f_ord[j]]` gather 0.622 a run (a prototype layout artefact), `in_deg[v]` RMW 0.333, `by[v]` 0.179, second classification pass ~0.25 |
| `chase_11_packed` | 11.427 ns a hop, 157.18 | ms x1 | E1 | same; 13.755 M hops x1 | fragment | Ir 112.60 a hop (a "1 load a hop" design measured at 112.6 Ir) |
| `dfs_11_packed` | 27.463 ns a contracted event, 308.56 | ms x1 | E1 | same; 11.235 M events x1 | **fragment**: one dictionary entry per piece, no dedupe; no CAP/MAXD refusal; pieces unsorted; no consumer format (no g1 flag, raw lengths) | Ir 362.0 an event |
| fixed W2 terms | 6.35 | ms x1 | E1/estimate (W2) | front 3.10 + roots 0.42 + dict copies 0.92 + meta 0.86 + wiring 1.05 | **inconsistent with the prototype**: W2's 0.92 is copies of D deduplicated words from a shared-trie walk, which the per-X-run contracted walk does not have | - |
| total measured | 686.10 | ms x1 | E1 | sum, "MLP-inc" | fragment | reproduced 686.29 |
| idealised floors | 62.29 (1->1), 58.73 (out_deg 1) | ms x1 | **assumed prices on E0 counts** | 17.51 merge (22 Ir, 0 Bcm, 0 memory) + 1.10 ns a hop + 2.0 ns an event + 6.35 + 0.83 | fragment (no in-degree, dedupe, chain strings, WS) | not lower bounds (s2 V3/V4) |
| doubling piece floor | >= 107.0 | ms x1 | E0 count x assumed 1.0 ns a piece | sum of p_act 6.89-7.31 r x 15.549 M | fragment (output writes only) | robust STOP |
| per-r L2 misses | merge 1.524, chase 1.144, dfs 0.574 (sum 3.242) vs W2 0.905, Open 0.59 | L2mr/r | E1 | per-unit x units/r | - | re-derived: 1.2934 x 0.8846 = 1.144; 0.7938 x 0.7226 = 0.574 |
| "L_runs 94.9 KiB, Psi_X 34.1 KiB (L1-resident!), Lambda 154.4 KiB" | entropy-style sizes | KiB/blk | E0 + formula | r(8 + log2(n/r)); pieces(2 log2 V + log2 D); 8 Lambda | **not working sets** | W2's Psi_X as consumed is pieces 103 KiB + links 119 KiB |
| deg-1 splices | 1.09-1.13 r | count | E0 | test_reductions | unpriced | s2 V5 |

**E1 re-derivation** (`tools/reprice.py`, `logs/reprice.log`).

The checkpoint's per-unit formula:

```
ns = Ir/4 x 0.2048 + Bcm x 3.65 + (L2mr - L3mr) x 1.33 + L3mr x 4.45 + L3mw x 0.614
```

This is reproduced to the third decimal, for example merge 13.771 against 13.764. It omits the D1-miss/L2-hit term
and moves every miss down one level.

spi--check's mapping charges each level at its own price:
- an L1 miss that hits L2: 1.33 (MLP) or 2.87 (dependent);
- an L3 hit: 4.45 or 14.0;
- DRAM: 27.9 or 87.8;
- an LL write line: 0.61.

On my counts that mapping gives:

| phase | ns a unit | ms x1 |
|---|---|---|
| merge | 26.53 | 412.4 |
| chase | 23.83 | 327.8 |
| DFS (independent prices) | 34.87 | 391.7 |
| DFS (dependent prices) | 53.25 | 598.3 |

Total **1,138.35-1,344.90 ms x1**: net 1.0x -1,051.5 to -1,258.1, checked -1,400.1 to -1,668.6. About 26% of the
merge's L2 misses are sequential (the classification pass), so the merge figure is slightly pessimistic. The
direction, a far worse body than B1, is not in doubt.

**Working set and traffic (s4).** These are estimates; the checkpoint states neither (`logs/ws_traffic_estimate.log`).
- Arrays the prototype allocates per mean block (r 66,530): 5,585 KiB, all live to block end.
- The walk phase alone holds 2,684 KiB: ln, x_base, node_meta, macro tables, chain arena, path, per-piece dictionary
  245 KiB and pieces. With the 0.88 MiB output that is 3,585 KiB > 2,048, so there is **no s4 credit**.
- The E1 LL (2 MiB) misses scale to 13.17 M read + 12.06 M write lines x1 = 1,615 MB, **>= 7.53 B/B** of output. That
  is a single-process lower bound, against W2 B1's >= +2.37.

## 6. Ledger map

| quantity | checkpoint | W2 | agree | note |
|---|---|---|---|---|
| runs, 24-block sample | 1,596,718 (66,530/blk) | 1,596,718 (spi--check) | agree | same blocks |
| x1 runs | 15.549 M | 15.549 M | agree | scale 2.0371 |
| forward events (uncontracted) | 1.8294 r (24) | 1.8294 r (24), 1.8383 r (117) | agree | identical walk |
| E_fwd census, 8 blocks | 1.9010 r | 1.8383 r TRAIN | not comparable | Block set (b090 high-r). b000 93,348 = W1's 93,348 exactly, so the definitions agree. contract_spi.py labels 1.9010 "W2", but it is the checkpoint's own 8-block figure |
| run-graph edges (mseg) | 1.2169 r (24), 1.2241 (8) | 1.2188 r (117) | agree | common refinement in both |
| trie nodes | 1.2036 r (8), root + continuing prefixes | 1.2354 r, leaves included | not comparable (definitional) | b000: 60,225 + D 2,895 = 63,120 vs W1 63,118 |
| pieces | 0.1007 r = 6,698/blk (24), unmerged final cells, = 1.566 M x1 | 6,515.8/blk (117, maximal); final cells 0.1015 r; raw pieces 1.577 M x1 | agree after definitions | b000: 5,308 cells vs 5,253 maximal pieces = r_L_X |
| word-level BWT runs r_L_X | 0.1014 r (8) | pieces 0.0999 r | agree | the census shows typed Psi_X pieces == r_L_X on every block (run/piece duality) |
| D | 3,711/blk (24) = 0.868 M x1 | 3,619 (117); 3,711 (24, spi-consumer s3.3); 0.863 M x1 | agree | |
| Lambda | 154.4 KiB/blk (24) | 153.1 (117); 154.4 (24) | agree | |
| V/m | not stated | 0.2723 | n/a | |
| out-degree-1 runs | 0.9022 r, non-X | 0.9075 r, all runs | agree | differ by the X runs (0.0055 r) |
| 1->1 runs / chains | 0.8846 r / 0.2660 r, static in = out = 1 | chain steps 0.8002 r, chains 0.2075 r, distinct chain runs 0.6887 r, dynamic | not comparable | Same sign as W2 B2: the static contraction hops more runs (0.8846 r) than the walk steps on chains (0.80 r) |
| doubling | 10 rounds, sum p_act 6.89-7.31 r (row-level absorbing map) | B2: 6 rounds, 1.63-1.78 r element-rounds (pass-through forest) | not comparable | different objects; both STOP |
| consumer ms | 23.57 | 23.57 | agree | |
| constructor ms | 686.10 (B2-type prototype) | 386.54 / 393.16 (B1) | not comparable (bodies) | per W2 event: 686.1/28.58 M = 24.0 ns vs 13.5; level-corrected 39.8-47.1 |
| ns an event | 27.46 a contracted event, 11.43 a hop, 13.76 a run | dfs2 11.07, merge3 4.10 | conflict resolved | different kernels; conversion conflict in s5 |
| L2 misses per run | 3.242 (sum) | 0.905 (B1), Open 0.59 | agree | W2 values quoted correctly |
| WS | entropy sizes only | B1 1,591 KiB peak; consumer 532 + 270; Open ~1,464 | not comparable | prototype estimate 2,684 KiB in the walk, 5,585 allocated |
| traffic | not measured | B1 >= +2.37 B/B | - | prototype >= 7.53 B/B (my estimate from their E1 counts) |
| singleton share | D_rep/D 0.1767; Lam_rep/Lam 0.1780; V_rep/V 0.8999 | none | new E0, reproduced | my probe: unique-prefix (one-row node) events 0.906 r = 48.4% of E_fwd, covering 7.8% of rows (4 blocks) |
| E_fwd - r split | step 0.6039 r, prefix 0.2971 r, next_in_X 0, origin 0 (8 blocks) | RSF N2 | new E0, consistent | next_in_X = 0 holds structurally (X is a byte class; p is the only exception) |
| 1->1 pigeonhole | is_11/r >= 0.5606 (actual 0.8846) | - | true, trivial | from sum max(0, deg - 1) = mseg - r on both sides; not in the Lean file |

## 7. Implications

**(a) What this checkpoint invalidates or narrows in W2**

- **Reopen condition (3) is unreachable for separator classes.**
  - Every row lies on an excursion from X, and forward cells lie in one destination L-run, so E_fwd >= r for every
    X. This is RSF N1. The checkpoint's `cell_refinement_lower_bound` formalises the counting step when instantiated
    with the destination run.
  - The census gives E_lit = 0.000 r for ',', ':', ',:' and '"' (E_fwd/r 1.56-2.34).
  - So "a separator class or block regime with events <= ~0.13 r" can hold only for blocks with r < ~300, or for
    retained sets that are mostly literal (RSF: Open 0.443 r, S u R 0.236 r). That is the P8/P10 regime, not a
    separator parse.
  - Proved: N1 plus the Lean counting lemma. Measured: E_lit on 4 classes x 8 blocks.
- **Reopen condition (1) is narrowed, for contraction and fast-forward.**
  - The budget after merge floor, fixed terms and guard is 29.14 ms.
  - Contraction changes the unit count only from 1.8294 r to 1.607 r (1->1) or 1.501 r (out_deg 1). The per-unit
    target therefore moves only from 1.02 ns to 1.17-1.25 ns (1.25-1.47 for an event, with hops at 1.10).
  - Meanwhile the measured units cost 11.4 ns a hop and 27.5 ns a contracted event (362 Ir), against 11.07 for
    W2's uncontracted event.
  - 1->1 classification also needs in-degree, a random RMW per edge (0.333 L2 misses a run in this layout). That
    breaks the "merge <= 22 Ir a run" clause.
  - Measured: E1 here.
- **Reopen condition (2) is narrowed, not invalidated.**
  - 82.3% of distinct words and 82.2% of Lambda (127 KiB/blk) are singletons.
  - A per-word constructor at <= 62 ns a word must therefore produce ~41 B of once-only text per singleton, which is
    <= ~1.5 ns a byte all-in.
  - The unique tails are where 48% of forward events sit.
- **Composition (the Psi_X-from-Psi_R row)** is untouched.
- **B2 (chain compression / fast-forward)** now has an independent E1 measurement of one member. The checkpoint's 686
  (1,138-1,345 level-corrected) is above B1's 386.5, which confirms B2's STOP. W2 had accepted the inventor's floor.

**(b) Open mechanisms the checkpoint proposes**

Only the singleton split: "handle cold singletons directly without materialising a 154 KiB dictionary or paying
>= 1.0 r random accesses to build Psi_X". **It is not genuinely different. It is the same interval dictionary with a
retained-set or composition split, and its premise fails on my E0 probe:**
- A walk pruned at unique prefixes still has **0.965 r events** (15.0 M x1).
- Even with the tails free, these need <= 29.14/15.0 M = **1.94 ns an event** against the measured 11.07.
- The tails (7.8% of rows) still need a decoder:
  - if Open's constructor is kept for them, the removed side falls to the closed composition row (ceiling -5.9 / +6.8
    ms x1 at floor prices);
  - if it is not kept, they must be walked, which is the B1 cost.

The falsifying experiment, were anyone to insist, is an E1 of the pruned walk, with the unique tails decoded by an
unchanged Open route on the same blocks. It is refuted if the walk costs more than 1.94 ns an event, or if Open's
constructor cannot be dropped. No new wave is warranted; the user's instruction excludes variants of the same
interval dictionary.

**(c) Over-claims**

1. "Independent mathematical refutation" and "tight event lower bounds". No Lean theorem bounds cost. The bound r is
   1.84x below the measured events.
2. The idealised floors are called "strictly above 53.83" and "even when every phase beats reality". They are assumed
   prices, 8.46 and 4.90 ms above the 53.83 line; at W2's condition-(1) event price the out_deg-1 core comes to ~49.6 ms.
3. "Theorem 7: p_psi = r". The statement is trivial and the claim is false in general (C2).
4. "lf ... into the contiguous F-bucket Y_c" is not proved; the theorem restates its hypothesis.
5. "Every distinct word forms one contiguous interval" is false for the wrap word (C3, cases 101/102).
6. "Psi_X = 34.1 KiB (L1-resident!)" and "Lam_rep 27.5 KiB L1-resident" are entropy sizes, not working sets.
7. "Omega(r) reads", "E_bwd >= max(r, N_frag)" and "no exact constructor can skip reading any L-run" are not
   formalised; the Lean lemma is a histogram triviality.
8. "The Lean executable safely refuses invalid inputs (falling back to Open's route)". It refuses valid periodic
   blocks that bzip2 decodes (C1), and fallback is not modelled.
9. "DFS events 2.53x fewer" and "graph 8.7x smaller". Total work units fall only 12% (1.8294 r to 1.607 r), and the
   measured body is 1.8x (2.9-3.5x level-corrected) W2's B1.
10. "Exposes the hidden random-access cost of in_deg[v]/by[v] tracking (1.524 L2mr/r during merge alone)". Only 0.51
    of the 1.525 is in_deg/by. 0.62 is a gather of F-ordered run lengths that a better layout avoids.
11. The E1 conversion is one level low (s5), so 686.10 understates the prototype.
12. The prose-fixture table's p_psi_X, D and Lambda are wrong (s4.1).
13. The REPORT's axiom column for `lexLt_append_of_prefix_free` is wrong (it is [propext]), and the W1 row's "~49" is
    mislabelled.
14. **No universal inverse-BWT impossibility is claimed.** The checkpoint scopes its STOP to SPI constructors (good).

**(d) Corrections W2's records need**

1. **CLOSURES W2 row 1 and spi--check s8.3, reopen (3).** Retire it, or restate it: "unreachable for separator classes
   by N1 (E_fwd >= r for every X; E_lit = 0 on ',', ':', ',:', '"'); chargeable events below r only for mostly-literal
   retained sets (the P8/P10 regime)".
2. **spi-forest-kernel s2 (root chunking) and W1 interval-maps I1/6.** "Words are prefix-free, so each word's origins
   form one X-rank interval" and "X-rank order is the suffix order of the word sequence" hold up to the wrap word. That
   word is the tail after the last separator; it returns to p and can sit strictly inside another word's interval (toy
   C3; cases 101/102, V = 9,003). Exactness and the "<= M - 1 duplicated words" chunking bound are unaffected; fk2 + ck
   are exact on 101/102.
3. **CLOSURES W2 row 1 status for B2.** "Accepted inventor floor" can add: "an independent E1 measurement of a 1->1
   chain-contracted walk gives 686 ms x1 (optimistic conversion) to 1,138-1,345 (spi--check level mapping), above B1;
   1->1 classification also needs per-edge in-degree".
4. **Optional, in RSF N1's wording.** State that "each psi piece holds a cell" means destination L-run classes. On
   psi's slope pieces, p_psi can be below r (by at most the 255 bucket boundaries), so N1's exact form is the
   destination-run one.
5. **Nothing changes in the destination ledger.** SPI's free-constructor ceiling (79.78 checked; 84.5 ms of lane left
   on the destination ledger) was never a route to 83.88 ms at ten workers. This checkpoint adds no incremental gain
   either.

## 8. Counterevidence and caveats

- My level-corrected re-price is pessimistic for the merge's sequential misses (~26% of its L2 misses). The
  checkpoint's is optimistic on every level. The truth lies between 686 and 1,345 ms x1, and both are far above 53.83.
- My scaled witnesses use high-r synthetic text (r/n ~ 0.5); they test exactness, not price. I ran W2's fk2 and ck
  binaries as built in spi--check (not rebuilt here).
- The singleton probe covers 4 TRAIN blocks, including b090 (high r; 14.4% of rows in unique tails there). The pooled
  figure is weighted by r.
- The out_deg == 1 core (Reduction C) has never been measured in E1 by anyone. Its closure rests on W2 B2's argument
  and on this checkpoint's measured contracted-event cost, not on a proved floor.
- The Lean file could be strengthened cheaply, but that would not move any verdict:
  - prove `decodeSpi (extractSpi L p sep) = refInvertBwt L p` for single-cycle L;
  - prove the cover + single-cycle guard equivalence (sum of first-return times over X = size of the psi cycles
    meeting X).

## 9. Open questions

1. Can the W2 psi-cover/chase guard sufficiency be proved in Lean? It is a short Kac-type identity for finite
   permutations and the one formal gap in W2's malformed-input story.
2. Is there any SPI-style constructor not built on forward cells, to which N1 does not apply, at <= 62 ns a word?
   Neither this checkpoint nor W2 has one. It would have to produce 127 KiB/blk of singleton text at <= ~1.5 ns a
   byte without per-byte inversion.
3. In-degree for 1->1 classification: would a sequential layout (F-ordered lengths stored once) bring merge_packed
   near merge3's 57 Ir? This is moot for the verdict (the contracted events alone are 309-598 ms), but it is the one
   prototype artefact the checkpoint mistook for a structural cost.

## 10. Reproduction

See `spi-foundations/commands.sh` (every command, in order). Key outputs:
- Lean: `logs/lean_compile.log`, `logs/lean_cex.log`.
- Reproduction: `logs/census_compare.log`, `logs/bounds24_compare.log`, `logs/reductions_compare.log`.
- E1: `out/cg_L2_fn.json`, `out/cg_L3_fn.json`, `logs/reprice.log`, `logs/merge_line_split.log`.
- Dictionary inflation: `logs/rs_instr_24_summary.log`.
- Adversarial: `logs/small_cex.log`, `logs/adv_synth.log`, `out/adv-w2-fk2.jsonl`, `logs/adv-ckpt-proto.log`.
- Probes: `logs/singleton_events.log`, `logs/prose_fixed.log`, `logs/ws_traffic_estimate.log`.
