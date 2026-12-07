# Choosing the output origin after RLE1

**Proved.** A worker can spell a block at a fixed offset, discover the maximum RLE1 expansion in the pass it already makes, and only then choose where the final bytes begin. Returning one contiguous slice of the worker's allocation gives exactly the source-to-destination displacements of a writer that knew the maximum before spelling. This removes an upstream information requirement. It also changes which bytes move. On a block with a positive peak, the current writer shifts the suffix beginning at the first token. The slice writer can move the prefix ending there instead. [Current finish][rle] · [Executable construction][head]

**Checked.** On Wikidata x4, 236 block occurrences have positive peak expansion. In every one the prefix is shorter. The difference is **186,789,824 logical source bytes of movement**. Every returned slice was compared with libbzip2 on the 431 source blocks. The late choice still pays for spelling in text order, finding the runs, compaction, CRC and the reader's copy. Its wall time and change in IMC bytes per decode are unmeasured. [Block rows][rows] · [Census and byte comparison][census] · [Integer totals][totals]

## What the receipts price

**Cited and checked.** The starting master is `dfb60144133fc9dfd37796b943beb2e4f02a1159`. The target is 83.88 ms for 838,800,784 decoded bytes. The 174.9 ms reference is pinned 10T/8W. The diagnostic matrix uses an unpinned 10T request with eight workers. At the starting master, the frontier fingerprint reader returns the reviewed carry fingerprint `0f93576aecf3b4999bb8819f995d5c7b38423053778053bf6d41dea2753e9d1d`. The unpinned matrix medians from its paired rows are 170.05 ms all-real, 161.39 ms with scanning ideal, 153.41 ms with construction ideal, and 108.71 ms with both ideal. Ideal RLE1/CRC alone gives 172.44 ms with its replay delivery. Those observations price their own delivery paths. [Contract][contract] · [Capabilities][cap] · [Matrix protocol][model] · [Fingerprint reader][front] · [Carry][carry] · [Matrix rows][matrix]

**Checked.** At evidence `1e8b4bab4347384c2fa8c9d9bdc1160341e7b52b`, the two archive SHA-256 digests match the pinned findings. Across the 72 raw child rows the output length and hash agree. The no-copy supplied-code arm with ideal MTF/RLE2 took 64.74 ms and 1.097 GB/decode, compared with 89.23 ms and 2.477 GB when the unread edge copy ran. In the restoration run, ideal MTF/RLE2 gave 63.03 ms and 1.059 GB, real MTF/RLE2 gave 82.75 ms and 1.298 GB with supplied codes, and real MTF/RLE2 with the control walk gave 107.49 ms and 1.807 GB. The 82.75 ms median leaves 1.13 ms in that cell. It gives no independent price for the following change. [No-copy raw archive][nocopyraw] · [No-copy scores][nocopy] · [Restoration raw archive][mrealraw] · [Restoration scores][mreal]

## What a length can tell the reader

**Proved under the stated interface.** The restoration harness provides one live 262,144-byte caller slice per blocking `Read`. Suppose decoding uses one pass, verifies a whole block before exposing it, and has access only to the current caller slice. At most `min(block length, 262144)` distinct bytes of that block can already occupy caller storage at verification. Even perfect advance lengths leave at least **594,447,008 bytes** of the x4 result to deliver into later calls. This bound gives the worker the best possible alignment and availability of each slice. It counts logical delivery, imposes no DRAM floor, and is conditional on one-pass decoding with this caller. A block-lending consumer has a different lifetime. [Actual child at its run pin][child] · [Reader and lending paths][reader] · [Per-block calculation][totals] · [Earlier delivery experiments][delivery]

**Cited.** The closest prior operations ask different questions of the same stages. The phrase-BWT experiment uses three backward extensions to certify a particular delimiter cannot start a quartet. The five-case action and word-DAG selector obtain lengths and errors given ordered pieces. The in-place scheduling experiment already finds each true marker in ordered bytes and compares ways of moving the suffix or staging output. A one-slice result fits inside the previously proposed vectored ready-block interface. The change examined here is when the owner must commit to byte zero. Prior-attempt searches used the frontier evidence reader at the starting pin for `quartet`, `decoded length`, `count byte` and `up-shift`, together with the journal, atlas and dead-end records. [Phrase cut][phrase] · [Five-case action][five] · [DAG selector][dag] · [In-place STOP][stop] · [Paid schedules][shift] · [Vectored delivery][vectored]

## Recover the length in row order

**Proved.** Write F for the sorted first column and FL for the inverse of stable LF. From a marked row p, emit F[p] and advance by FL. For the row-set calculation below assume that one lap visits all n rows. Start the interval for byte a at its F bucket. Extend an interval [l,r) to the left by a using the two endpoints C[a] + rankₐ(L,l) and C[a] + rankₐ(L,r), where rank excludes its endpoint. Stability maps precisely the a-predecessors in [l,r) to this interval. Three extensions therefore list every cyclic start of four equal bytes, in at most 256 intervals. [Earlier affine FL proof][affine] · [Rank/select implementation][census]

**Proved.** For each listed start, inspect its next four FL steps. Returning to p on steps one through three means the quartet straddles the finite cut and is discarded. A return on step four leaves a valid quartet without a count. Otherwise the fourth step gives the count byte in F. On the finite reading, link each remaining start to the next one only if their distance is at most four. These links form disjoint chains. Within a chain accept its first start, then the first start at least five positions after each accepted one. Between chains the preceding token has consumed at most five encoded bytes, so the first candidate of the next chain is free. This is the scalar parser's greedy rule. An accepted count x contributes x−1 to length relative to n. An accepted terminal quartet gives `RunUnfinished`. Chain totals commute. The algorithm orders only competing candidates and never gathers ordered Open spellings. For n<4 the finite length is n at every valid primary. [Scalar parser][rle] · [Small checker][small] · [Run-index checker][census]

**Checked.** A six-byte primitive example shows why both the links and the cut matter. For encoded bytes `00 00 00 00 00 ff`, starts zero and one qualify. Taking both predicts 259 decoded bytes. The first consumes the fifth zero as its count, the last byte is a literal, and the true length is 5. Rotating the same column to `00 00 00 ff 00 00` gives length 6. Rotating to `ff 00 00 00 00 00` leaves a terminal quartet that the previous token consumes, so rejecting at discovery would reject a valid reading. On the arbitrary multicycle column `00 ff ff ff ff ff`, FL is the identity and marks zero and one produce lengths 5 and 260. Thus a global row count needs an orbit condition. Periodic valid streams and arbitrary columns must retain a real fallback if the length is used as an exact result. The late-origin writer below has no orbit precondition. [Reconstructible witnesses][small]

**Checked.** The frozen all-block census reconstructed the coded columns, checked the x1 compressed SHA-256 and block CRCs, and verified all 431 marked orbits have full length. The sparse result agreed with the independent ordered parser on every selected start, count row and count value, and with libbzip2 on decoded length. There are 12,030 cyclic candidates and **12,029 finite candidates**. The remaining candidate wraps on a one-byte block. Every finite candidate is an isolated accepted token, including 10,752 zero counts. The full-orbit checks on all binary columns through length ten and ternary columns through seven cover 5,191 marks, including 458 with overlaps and 200 unfinished readings. Corpus simplicity would have hidden both bugs. [First freeze][reg] · [Windows][windows] · [Preparation][prep] · [Census][census] · [Rows][rows] · [Finite checker][small]

**Checked cost.** A u32 length per block is 6,896 B at 1,724 x4 occurrences (1,724 B if the oracle stores each x1 block once). The reference rank/select directory appends two u32s per maximal L run. Rebuilding it on every occurrence writes **484,738,752 B of run records** before alphabet directories, allocation slack or candidate storage. Its peak per-block run payload is 1,439,776 B. The x4 calculation makes 309,496 rank, 192,468 select and 384,932 F-bucket queries. These are queries, each implemented by search. The separate proof check builds dense FL and reads a full lap to certify the domain. MTF/RLE2 encounters the L runs but supplies neither this directory nor the orbit certificate. These costs earn no deduction from measured DRAM or wall time. [Run producer][fold] · [Census][census] · [Rows][rows] · [Totals][totals]

## What the in-place writer needs

**Proved.** Let d be decoded bytes so far minus encoded bytes consumed at a token boundary, and let H be its maximum, including zero. Each literal changes d by zero. A five-byte run token changes it by x−1. A writer that first reads the current token and uses exact-width stores can safely compact forward with its source H bytes ahead of its destination. Its next output end never exceeds its consumed source end. Final length gives only the last d. The rotations `AAAA 00 BBBB 02` and `BBBB 02 AAAA 00` (letters are literal ASCII; counts are hex) share one last column and length ten, yet have H=0 and H=1. [Production computation of shift][rle] · [Rotation check][head]

**Proved.** A component j has net change dⱼ and maximum internal prefix change hⱼ, including zero. Given the components in unknown order, the tight upper bound on H over permutations of those components is

$$
U=\sum_j \max(d_j,0)+\max_j\bigl(h_j-\max(d_j,0)\bigr).
$$

For an empty family take U=0. At a peak inside j, earlier components can contribute at most the positive totals of all other components. Placing those first, then j, attains the bound for that j. The bound concerns arbitrary component orders consistent with these summaries. Extra constraints from a particular BWT may rule out some orders. A writer permitted to grow after consuming its final token can also need less initial space. [Second freeze][preg] · [Permutation and writer checker][head]

**Checked.** On x1, H has maximum 193 B and U has maximum 212 B. U equals H in 341 blocks. H is zero in 372 blocks and U in 335. The minimax checker compared 30,941 distinct component orders. A second finite check tried 12,941 source-gap hints, including underestimates. Before any store that would reach unread input, it retained that suffix and continued from it. All outputs and scalar error prefixes agreed, including 167 fallbacks followed by an unfinished run. An implementation can treat a gap as a hint while leaving the real token parser responsible for errors. The source and destination bounds must cover the actual store width, including any SIMD overstore. [Headroom checks][head] · [Rows][rows] · [Production wide fill][rle]

## Choose the slice after spelling

**Proved.** Reserve P=256 bytes at the beginning of a private slot. Have the existing emitter write the pre-RLE1 bytes at [P,P+n). Run the ordinary ordered token discovery and compute H. When H≤P, choose the decoded slice origin b=P−H. Compact forward to [b,b+decoded_length), taking the real CRC over that slice. Source and destination addresses are exactly those of a source at H and destination at zero, both translated by b. Every literal move, self-copy avoidance and token fill therefore has the same extent. Also b+decoded_length≤P+n. When H=0 the existing spelling already begins at the correct returned address. When H>P, use the existing finish on the intact spelling before any speculative compaction, charging any normalization or staging. Two consecutive maximal count tokens can give H=508. This construction uses only the ordinary ordered token discovery, and it also works for repeated marked cycles. [Implementation being transported][rle] · [Translated-slot reference][head]

**Proved.** A literal interval after net growth d requires a move exactly when the effective gap G differs from d. Thus for G>H every ordinary literal moves. If the first token begins at f and 0<H≤min(n,P), the baseline shifts n−f bytes before compaction and keeps its first f literals in place. At effective gap H, the translated layout moves those first f literals and pays the same post-token literal moves. The saving is exactly **n−2f**. A late first token can make this negative. Both f and H are available before any source mutation, allowing a real consumer to choose the shorter move or fall back. The earlier split schedules also reduced movement and lost their timing gate. Their input was already at byte zero. The identity above prices the logical effect of changing that premise. [Current finish][rle] · [Prior schedules and timings][shift] · [Movement checker][totals]

**Checked.** The table applies the same finish schedule to all 1,724 block occurrences. It counts source lengths of non-self moves. Each such length has a logical read and a logical write. Token fills total 215,136 output bytes in every row. Restricting the comparison to the 932 Open occurrences using the existing admission list gives the **same 186,789,824 B difference**. All 59 distinct shifted blocks have 2f<n. The fixed 256 B comparison uses source origin 256 and destination zero throughout. The late-choice row writes at that same source origin and returns the interior slice. The old maximum of 193 B was already public when the 256 B comparison was specified. These are complete-corpus counts, with no held-out timing prediction. [Frozen control][freg] · [Old shift census][oldshift] · [Open admissions][openrows] · [New rows][rows] · [Totals][totals]

| Worker-slot schedule, Wikidata x4 | Initial suffix moved (B) | Other literal movement (B) | Total moved (B) | Reduction (B) |
|---|---:|---:|---:|---:|
| Current in-place finish | 199,590,236 | 745,981,612 | 945,571,848 | 0 |
| Fixed 256 B gap, origin zero | 0 | 838,585,648 | 838,585,648 | 106,986,200 |
| Supplied U, origin zero | 0 | 781,316,172 | 781,316,172 | 164,255,676 |
| Supplied H, or origin chosen after spelling | 0 | 758,782,024 | 758,782,024 | **186,789,824** |

**Checked.** The translated-slot checker also exercises 1,400 finite layouts, including 189 malformed inputs, 45 prewrite declines above the cap, 23 cases at H=256 and 833 at H=0. The C++ corpus check constructs the actual returned bytes in a padded private slot. These checks exercise the extracted finish. Native integration and its malformed-stream behavior remain unverified. A native refinement must keep checked sizes, pointer validity over reserve, intact unread input on fallback, actual block/stream CRC validation, error precedence and the same caller-visible successful prefix. Neither a supplied length nor a stored CRC authenticates output. [Finite writer][head] · [Corpus writer][census] · [Owned decode and CRC][lib] · [Reader][reader]

## The physical distinction

**Proved accounting; physical effects unmeasured.** The late-choice result adds up to 256 B of leading address space per live slot. A packed u16 start consumes 3,448 B for all 1,724 results (1,864 B on the 932 Open results alone). The vector length can give the slice end. Actual Rust field padding, vector capacity, initialization, trailing SIMD margins, ready queue and free-pool retention all need charging. A length, U or H oracle using u32 consumes 6,896 logical bytes x4 if supplied on every block. Late choice removes the need to deliver any pre-spell scalar or build its run index. It adds a downstream start field and a start-aware consumer. It still pays all 838,800,784 B of ordinary reader delivery in the diagnostic. The proposed wall saving and IMC read/write deltas are **unknown**. The often tempting doubled figure, 373,579,648 B, counts logical load plus store volume. Only the IMC can price the physical traffic. [Reader and ready-byte accounting][reader] · [Producer/consumer cost rule][cost] · [Movement census][totals]

**Conjectured, with a discriminating test.** Use the restoration run's unpinned SCa0 cell, real MTF/RLE2, ideal scan/construction, supplied codes/order, skipped edge copy, ordinary 256 KiB reader, and the same 932 Open blocks. Leave other routes on their control paths. Compare three arms in 12 complete interleaved paired rounds. A is the existing zero-origin finish. B emits directly at +256 and receives the recorded u16 result start for those 932 blocks, charging 1,864 B of replay values, the real run discovery, all stores, CRC and ready-slice delivery. C replaces the replay lookup with P−H from the real finish. Both use bounded writes and return the same slice, and charge pad initialization, fallback, ready/recycle and the original caller copy. Moving a finished spelling into a padded slot would add a full worker copy and answer a different question. The supplied start first tests the delivery. The paid arm tests acquisition by the existing finish in the same rounds. An oracle start must pass bounds checks against the current run list before any write. No row-order constructor is required for either arm. [Run registration and validity rules][mreg] · [Emitter at the diagnostic pin][emitter] · [Atlas budget][atlas]

**Conjectured decision rule, fixed here before timing.** Reuse that scorer's round pairing, interval method, temperature and exact-output VOID rules. Treat a control median outside the original 79.186–91.998 ms round range, or fewer than eight control rounds at or below 83.88 ms, as a changed cell. Verify equal plan, all 932 Open entries, identical actual slice hashes and total caller copies, zero copy of an already-complete spelling into the padded slot, and count fallbacks, worker shifts, literal moves, ready bytes and peak allocation. Measure read and write IMC bytes per decode with per-child idle correction. Missing counters leave the DRAM comparison unresolved. Preflight malformed, short reads, cancellation, mixed read/read_block, run-only and short-cycle cases, with real CRCs and poisoned caller buffers. Owned-Vec callers must receive a normalized vector or use their current path. The `Read` arm may simply initialize the reader cursor to the worker's slice start. Preserve the logical ready-byte cap and separately report physical capacity. [Child][child] · [Ready and read_block][reader] · [Diagnostic rules][mreg]

**Conjectured decisions.** Require median ≤83.88 ms, at least 8 of 12 rounds at or below 83.88 ms, and an upper paired 95% wall ratio below 1 against A to credit either challenger with headroom. If C earns it, restoring upstream work can use the measured paid slice directly. If only B earns it, test the origin handoff and its placement under load before pricing a constructor. If neither earns it, keep the algebra and counts and stop this placement route in this cell. Without a paid crossing, the allowable constructor cost stays unpriced. The pinned 10T/8W target would still require its own composed measurement. [Model protocol][model] · [Registration][mreg] · [Contract][contract]

## Reproduction

**Checked.** Run the following from a checkout containing the companion files. The fixture preparer authenticates the compressed windows and checks the individual libbzip2 block CRCs. The census reconstructs the actual L column and checks the full-orbit guard, selected rows, lengths, decoded bytes and literal movement. It writes a TSV that can be compared byte for byte with the archived rows. [Preparation][prep] · [Census][census] · [Rows][rows] · [Reference checkers][head]

```sh
set -eu
J=docs/journal/2026-12-05-algebra-of-computational-structures
Q="$J/rle1-length-from-quartets"
W=$(mktemp -d)
git fetch --depth=1 origin a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows/wikidata-20261019 | tar -x -C "$W"
python3 "$J/assembly-checks/assembly_open_prepare.py" "$W/windows/wikidata-20261019" "$W/blocks"
c++ -O2 -std=c++17 -c "$J/assembly-checks/assembly_open_census.cpp" -o "$W/column.o"
objcopy --redefine-sym main=unused_assembly_census_entry "$W/column.o"
c++ -O2 -std=c++17 "$Q/census.cpp" "$W/column.o" -o "$W/census"
"$W/census" --self-test
"$W/census" "$W"/blocks/*.block > "$W/rows.tsv"
cmp "$Q/corpus.tsv" "$W/rows.tsv"
python3 "$Q/check_small.py"
python3 "$Q/check_headroom.py"
python3 "$Q/totals.py"
```

[rle]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/src/rle.rs
[reader]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/src/parallel.rs
[lib]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/src/lib.rs
[fold]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/src/runs/fold.rs
[cap]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/CAPABILITIES.md
[contract]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/DECODER.md
[model]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/MODEL.md
[front]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/tools/frontier.py
[carry]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/model/2026-12-07-carry-2616-review.md
[matrix]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/model/2026-12-02-wikidata-x4-10T-unpinned-i9-scmrd.jsonl
[nocopy]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/research/composition-probes/oracle-crossing-composition/nocopy/findings.tsv
[mreal]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/research/composition-probes/oracle-crossing-composition/mreal/findings.tsv
[mreg]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/research/composition-probes/oracle-crossing-composition/mreal/README.md
[openrows]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/docs/journal/2026-12-05-algebra-of-computational-structures/return-word-routing/open-word-counts.tsv
[delivery]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/docs/journal/2026-11-24-algorithm-level/delivery/README.md
[phrase]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/docs/journal/2026-11-18-astra-investigation-1.md
[five]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/atlas/products/2026-12-02-rle1-five-case-summary.md
[dag]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/atlas/products/2026-12-02-rle1-dag-output-select.md
[stop]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/dead-ends.tsv
[shift]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/research/composition-probes/rle1-inplace-shift/INVESTIGATION.md
[oldshift]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/deltas/2026-12-02-rle1-inplace-shift.md
[vectored]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/docs/journal/2026-11-27-explore/vectored-delivery-boundary.md
[affine]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/docs/journal/2026-11-18-astra-d-memory/proof.md
[prep]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
[cost]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/docs/journal/2026-11-20-producer-consumer-cost.md
[atlas]: https://github.com/lmmx/mibz2/blob/dfb60144133fc9dfd37796b943beb2e4f02a1159/frontier/atlas/README.md
[small]: https://github.com/lmmx/mibz2/blob/989732e8efbf672bea52b719e2abea66456ec3fc/docs/journal/2026-12-05-algebra-of-computational-structures/rle1-length-from-quartets/check_small.py
[census]: https://github.com/lmmx/mibz2/blob/989732e8efbf672bea52b719e2abea66456ec3fc/docs/journal/2026-12-05-algebra-of-computational-structures/rle1-length-from-quartets/census.cpp
[totals]: https://github.com/lmmx/mibz2/blob/989732e8efbf672bea52b719e2abea66456ec3fc/docs/journal/2026-12-05-algebra-of-computational-structures/rle1-length-from-quartets/totals.py
[head]: https://github.com/lmmx/mibz2/blob/989732e8efbf672bea52b719e2abea66456ec3fc/docs/journal/2026-12-05-algebra-of-computational-structures/rle1-length-from-quartets/check_headroom.py
[rows]: https://github.com/lmmx/mibz2/blob/989732e8efbf672bea52b719e2abea66456ec3fc/docs/journal/2026-12-05-algebra-of-computational-structures/rle1-length-from-quartets/corpus.tsv
[windows]: https://github.com/lmmx/mibz2/blob/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019/wikidata.json
[reg]: https://github.com/lmmx/mibz2/blob/5ed0ce01d25c71676cb7307a6a95e6ae418045de/docs/journal/2026-12-05-algebra-of-computational-structures/rle1-length-from-quartets/registration.md
[preg]: https://github.com/lmmx/mibz2/blob/4c93e67ac014dac8462a4e87c0fc0754788058ba/docs/journal/2026-12-05-algebra-of-computational-structures/rle1-length-from-quartets/placement-registration.md
[freg]: https://github.com/lmmx/mibz2/blob/62d1450538cf84f12162a56d041a75c26c962d1c/docs/journal/2026-12-05-algebra-of-computational-structures/rle1-length-from-quartets/placement-registration.md
[child]: https://github.com/lmmx/mibz2/blob/d8425ffa74343306cb4b4714a7943aa4b894866b/research/composition-probes/oracle-crossing-composition/mreal/src/main.rs
[emitter]: https://github.com/lmmx/mibz2/blob/d8425ffa74343306cb4b4714a7943aa4b894866b/src/open/lanes/crossing.rs
[nocopyraw]: https://github.com/lmmx/mibz2/blob/1e8b4bab4347384c2fa8c9d9bdc1160341e7b52b/oracle-crossing-nocopy/run-20261207T011001Z.tar.gz
[mrealraw]: https://github.com/lmmx/mibz2/blob/1e8b4bab4347384c2fa8c9d9bdc1160341e7b52b/oracle-crossing-mreal/run-20261207T013247Z.tar.gz
