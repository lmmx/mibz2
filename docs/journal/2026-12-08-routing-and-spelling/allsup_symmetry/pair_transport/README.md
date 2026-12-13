# Pair transport — reconstructed research bundle

The initial `pair-transport.zip` was not recoverable from the prior session. This archive is a reconstruction, not a byte-identical copy. It combines a newly tested dense reference for the original commuting-repair experiment with the unmodified surviving follow-up archive files in `followup/`. The latter contains the compressed run-based interval constructor, improved paired-return reader, proofs, independent linear algebra checker, original six-block input hashes and measured CSV files.

## Run the reconstructed initial experiment

```sh
g++ -O3 -std=c++17 pair_transport.cpp -o pair_transport
./pair_transport --self-test
./pair_transport /path/to/admitted-bwt/block-0.L 264045
python3 run_pair_transport.py /path/to/admitted-bwt new-results.csv
```

The six original raw columns are available on the `data/admitted-bwt` branch of [lmmx/mibz2](https://github.com/lmmx/mibz2/tree/data/admitted-bwt/admitted-bwt). They are not included. Input hashes and primary rows are in `followup/run.py`. The reference builds dense maps and is intended for correctness and reproduction of correction/anchor counts, not performance. It uses the same run refinement and weighted parity phase selection as the surviving follow-up. The `wide` policy skips width-one constraints; `forest`, `zero`, and `left` are controls. The reconstructed executable passed 73,736 marked binary column/depth cases in this session (see `self-test.txt`). Real-block data were not rerun in this session.

## Mathematical construction

Source: John David Allsup, *On groups and initial segments in nonstandard models of Peano Arithmetic* (2007), Proposition 5.3.8, printed pp. 69–70, and Lemmas 5.1.4–5.1.9. The finite algorithm is an adaptation, not a theorem stated in the thesis.

Let p=FL=LF^{-1}, with F[x] emitted on leaving x. Refine the run strips by intersections with the next site partition. Assign each site an absolute parity bit; make t exchange neighbouring rows whose left endpoint has that parity, leaving fringes fixed. A translated overlap x -> y favours phase[u] XOR phase[v] = (x XOR y) & 1. Weighted parity union-find greedily preserves large compatible contacts. The heuristic need not find a globally optimal phase assignment.

Set s=p t p^{-1}. Both s and t are adjacent matchings. After shared edges are removed their union consists of alternating paths. For a nontrivial path C with v vertices, the optimal number of changed coordinates is floor(v/2)+1. Indeed the maximum number of fixed coordinates in C is floor((v-1)/2): each intersecting pair assignment preserves one common vertex, and the pair-intersection graph is a path with a maximum matching obtained by left-to-right greedy matching. No noncommon singleton can be preserved. Complete unmatched pair and singleton assignments globally (the orbit counts agree because s and t are conjugate). Shared pairs and shared fixed points need no edits. Thus an optimal h conjugating s to t can be constructed, and g=h p commutes with t and attains the Hamming minimum. The dense reference checks this optimum against the interval scan on every run.

Let d=g^{-1}p and A=supp(d) union {primary}. Since d permutes A and fixes its complement, the positive first-return map satisfies R_A^p=R_A^g d|_A. The corresponding word is the g-return word from d(x), replacing its initial letter with F[x]. All subsequent steps up to the next anchor occur outside the correction set. Concatenating the corrected returns around the primary gives the exact marked period; on a short cycle, repeat the period to the requested block length. The reference compares bytes and period with ordinary inverse BWT. The code does not assume that every cycle meets A.

The surviving follow-up goes further: it removes interrupted pairs, contracts intact paired interiors in interval coordinates, and absorbs singleton paths before grouping the residual edges. See `followup/README.md` for the exact algorithm, proofs, limitations and reproduction commands.

## Historical results

`historical-counts.csv` extracts the Hamming correction and baseline counts from the preserved follow-up CSV, and includes the previously reported pooled original final visits (correction support plus one primary per block in the historical experiment). They are historical counts, not a new performance measurement. The reconstructed exact repair may retain a primary already in its correction support, and need not reproduce the original anchor convention in that case. Historical depth-three counts: 5,399,692 rows; 895,391 Open width-16 visits; 190,507 final visits in the initial experiment; 263,450 paired interval steps; 576,242 singleton interval steps. The last two are the original conversation's reported measurements, with paired steps also preserved in the follow-up data; the lost original singleton constructor and its raw measurement file are not recoverable here. The subsequent constructor instead measures 378,033 singleton jump probes and 80,251 outer visits. No end-to-end speedup is claimed.
