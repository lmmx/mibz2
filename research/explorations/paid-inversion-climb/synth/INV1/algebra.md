# INV1 algebra: covered by climb instance w

Status: COMPLETE for climb instance a (principal redirect, 2026-12-24). Verdict: STOP here as a duplicate; no further invention or pricing belongs in this file. The algebra cell is run early, with the first cells' results, by climb instance w as task feed-w-algebra: synth/C/w-feed-w-algebra.md and its --k--check.md files (ranking synth/RANK-w.md, pool synth/pool-w.jsonl). An instance-a inventor reaching this file returns one candidate with verdict stop, key cell-algebra-covered-by-w, and this path as its witness.

## Instance-a inventor record (2026-12-24, at local HEAD 0843b1c44f)

The instance-a cell-algebra inventor reached this file and returned one candidate: verdict stop, key `cell-algebra-covered-by-w`, this file as its witness. It adds no invention or pricing. It only re-ran the cover's witness, because the climb skips the checker for inventor STOPs and w's cell STOP has had no independent check.

- **Cover.** w's `alg-five-families-stop` ([../C/w-feed-w-algebra.md](../C/w-feed-w-algebra.md), commits 93666760df and 0e4d435c47). synth/MANIFEST.md lists it as pruned (inventor STOP), with a charged ceiling of 7.16 ms x1 (9.26 held-out) and a realistic saving of 0.
  - The five directions this cell names are each built as an exact body there: Lyndon/BWTS (A1), cycle leaders (A2), the factorisations `ExitLinks` and nibble radix (A3a, A3b), S-adic/IET level 2 `PsiPieces` (A4), and sorting/batch inversion (A5). The identifier-streak m-cut is A6.
  - The best ceiling is A4's, and it is below the 10.58 bar even with every new band free.
- **Rerun 1: w's own scripts.** `alg_census.py` and then `alg_price.py` were run unchanged in a scratch mirror, with outputs and `ALG_SCRATCH` outside the repository. They reproduce the committed `../C/scripts/out/alg_census.json`, `alg_price.json` and `alg_price.txt` byte for byte (`cmp`, `diff`).
- **Rerun 2: an independent recount with separate code.** `python3 research/explorations/paid-inversion-climb/synth/C/scripts/alg_dup_check.py` takes about 2.5 s and writes `../C/scripts/out/alg_dup_check.json`. It shares no code with w's scripts.
  - **psi.** Recomputed from L by per-byte counting, it equals the captured psi on 16/16 blocks.
  - **One cycle.** The captured walk is a psi orbit and a permutation of the n rows, so psi is one n-cycle on 16/16 blocks. This is PROVED per block, and it is the premise of A1 and A2.
  - **Pieces.** Psi_S was rebuilt from the walk and the thin rows, with byte-compared return words:

    | count | x1 | dev |
    |---|---:|---:|
    | m | 1,122,942 | |
    | unlabelled pieces | 663,102 | |
    | labelled pieces | 754,591 (648,918 singletons) | 1,114,236 |
    | non-literal visits | 194,834 | |

    Every count equals w's.
  - **Ceilings.** A3a's ceiling recomputes to 5.06 ms x1, and A4's ceiling from its components to 7.16. With A4's selection held fixed, it reaches the bar only when a removed visit is worth 3.01 ns (w gets 3.00 with reselection). The recorded prices are 2.17 ns realistic and 2.6 optimistic, and the one measured value is 1.93.
- **Verdict.** The cell STOP stands at this head: the largest charged ceiling in the cell is 7.16 ms x1, below 10.58.
- **Mirror commands.** `$SP` is any scratch directory outside the repository:

  ```
  INV=/home/user/mibz2/research/explorations/paid-inversion-climb
  M=$SP/mirror
  mkdir -p $M/synth/C/scripts/out $SP/npy
  cp $INV/synth/C/scripts/alg_census.py $INV/synth/C/scripts/alg_price.py $M/synth/C/scripts/
  ln -s $INV/captures $M/captures
  ln -s $INV/synth/tools.py $M/synth/tools.py
  cd $M/synth/C/scripts
  ALG_SCRATCH=$SP/npy python3 alg_census.py
  ALG_SCRATCH=$SP/npy python3 alg_price.py
  cmp out/alg_census.json $INV/synth/C/scripts/out/alg_census.json
  cmp out/alg_price.json $INV/synth/C/scripts/out/alg_price.json
  ```

  The two scripts take about 17 s and 1 s.
