# Frozen question: absorbing first-hit bands

Baseline: cb6fc017f0441e3878387bc6c75c908c36661396. Sources: labelled-band
composition, sparse-labelled-coordinates, and labelled-return-bands receipts.
This follows their explicit unresolved return-aware composition connection;
it does not repeat rank conversion or unrestricted labelled powering.

Given a permutation p on [0,n), finite source byte words, and an anchor set A,
F_t(x) walks at most t steps, stopping at the first **positive** hit of A.
It returns original destination, ordered word, and a done bit. On no hit,
it returns p^t(x) and remains active. F_0 is identity and active everywhere.
Question: although stopped images overlap, are the active images injective,
and does band-only absorbing composition F_t followed by F_s preserve the
bound B_raw <= min(n, B_t+B_s-1)? Can restricting F_T to A, T >= n,
recover exact first returns without requiring cycles missing A to terminate?

Before data: prove or refute the contract, additive refinement bound, and
anchor-induced cycle/marked-start coverage. Supply a standalone Python band
operation using exact word DAGs, an independent row-walk oracle, and invalid
input tests. Reject overlapping active images; do not require all images to
be disjoint. Keep no uncharged row table inside the band operation. Explain
why variable-depth active maps need an extra injectivity certificate.

Finite falsifier: exhaust permutations, binary source labels and every anchor
mask (including empty) through n=4; exhaust permutations/masks through n=5
with deterministic distinct multibyte labels; compare depths 0..2n and
mixed-depth compositions (including zero). Verify doubling to >=n, first
returns, restricted cycles and repeated marked-cycle emission. Add 1,000
seeded cases through n=64 with empty/multibyte words and up to 2n depth;
rotation and multicycle guards through n=64; malformed cover, image, word,
state and active-overlap fixtures. Search one explicit variable-depth failure
and exhibit a small terminal/nonterminal overlap example.

Budget: 90 minutes wall for one contribution, one 180-second/256-MiB checker
run (repair genuine checker defects then rerun within 600 cumulative CPU
seconds). No corpus, comparative timing, Rust/production changes, catalogue,
workstation, external package, or recruitment. PASS means exact finite checks
and a stated mathematical proof under its precise assumptions; a counterexample
narrows the claim. Band count is not a byte or speed claim. Charge retained DAG
nodes, payload, selector, sorting, lookup and extraction; singleton transcripts
remain charged and are never a claimed compressed decoder product.
