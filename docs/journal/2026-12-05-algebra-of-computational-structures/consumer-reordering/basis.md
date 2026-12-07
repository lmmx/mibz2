# Reproduction of the compulsory-end and incoming-word results

**Checked.** `git ls-remote` returned `1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b` for `refs/heads/master` on entry. All paths in this receipt are relative to that commit unless explicitly pinned otherwise. `J` below means `docs/journal/2026-12-05-algebra-of-computational-structures`.

**Checked (inputs).** The preparation script checked the SHA-256 of each of twelve windows, recovered 431 blocks with libbzip2 block CRC validation and reproduced x1 compressed corpus SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`. Inputs are `windows/wikidata-20261019/` at `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`. Commands below reproduce both checks from the root of the pinned checkout.

```sh
set -eu
J=docs/journal/2026-12-05-algebra-of-computational-structures
W=$(mktemp -d)
git fetch --no-tags --depth=1 origin a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows/wikidata-20261019 | tar -x -C "$W"
python3 "$J/assembly-checks/assembly_open_prepare.py" "$W/windows/wikidata-20261019" "$W/blocks"
python3 "$J/wiring-order/check_terminal_order.py"
python3 "$J/return-word-routing/check_return_words.py"
c++ -O2 -std=c++17 -Dmain=assembly_census_entry -c "$J/assembly-checks/assembly_open_census.cpp" -o "$W/column.o"
c++ -O2 -std=c++17 "$J/wiring-order/forced_cut_census.cpp" "$W/column.o" -o "$W/cut"
"$W/cut" "$J/return-word-routing/open-word-counts.tsv" "$W/blocks" > "$W/wiring.tsv"
cmp "$W/wiring.tsv" "$J/wiring-order/by-block.tsv"
python3 "$J/wiring-order/summary.py" "$W/wiring.tsv" > "$W/wiring-summary.tsv"
cmp "$W/wiring-summary.tsv" "$J/wiring-order/summary.tsv"
c++ -O2 -std=c++17 "$J/return-word-routing/open_word_counts.cpp" "$W/column.o" -o "$W/words"
"$W/words" "$W"/blocks/*.block > "$W/words.tsv"
cmp "$W/words.tsv" "$J/return-word-routing/open-word-counts.tsv"
```

**Proved (scope of the starting obstruction).** Within a segment, each queue emits a subsequence of nondecreasing final bytes. A gap straddled by no dictionary occurrence must be a boundary in every permissible parse. Seventeen such ends in strictly descending byte order in a segment need seventeen queues. A new cut breaks at most one disjoint certified window. This proof survives changing synonym IDs, freely adding literal occurrences and relocating cuts. A consumer that stores a word and emits it after a later word changes the subsequence condition. The proof then supplies no bound on how much storage or movement that consumer needs. See `J/which-word-ends-survive-reordering.md` and `J/wiring-order/forced_cut_census.cpp`.

**Checked (finite and corpus reproduction).** The Python FIFO checker examined 37,869 marked laps, including 31,008 short ones, and checked 1,176 attainable outputs by queue simulation. The C++ checker matched the decoded pre-RLE1 lap bytewise, checked admission against the independent ledger, and reproduced `J/wiring-order/by-block.tsv` (SHA-256 `b367711d1ab3406a432acf1dcfdeae0b9da348cbcd7a7bff101db5ab8be1bd5d`) and `J/wiring-order/summary.tsv` byte for byte. Among 26,567,581 native returns, 17,794,044 ends were compulsory. The minimum `forced_witnesses16` was 302 on block 061. All 233 blocks exceeded 16. The separate common-alphabet test, `A17_witness_groups > 16`, certified 81 blocks even with a per-block bucket permutation. Four repetitions gave 435,868 witnesses before the cut allowance and at least 420,956 after deducting 16 cuts on each of 932 visits. These are disjoint witnesses to a FIFO restriction, with no universal byte price per witness.

**Checked (incoming words).** The finite inverse checker reproduced 30,557 sections and 95,213 starting rows, including equal periodic readings. The packed query checker reproduced `J/return-word-routing/open-word-counts.tsv` byte for byte (SHA-256 `b86b71a1d6323780f2befad7f71b90b329bd44dfc6a830481bf8c5fcf880dd60`). Following the checker for every native edge yielded 72,194,766 B of complete block-local packed images against 106,270,324 B of four-byte edges on x1, and 215,165,846 sibling-end comparisons over 26,567,581 transitions. The theorem concerns the word arriving at each destination in retained-row order. These counts concern a specific packed lookup that recovers the exact successor. Neither operation supplies destination-to-text coordinates during wiring. See `J/recovering-open-returns-from-incoming-words.md`, `J/return-word-routing/check_return_words.py`, `J/return-word-routing/open_word_counts.cpp` and `J/return-word-routing/open_word_routing.hpp`.

**Checked in source (within-bucket tie order).** In `src/open.rs`, `piece` enqueues increasing retained ranks `f.m..f.m+w` for byte `c`, then advances `f.m`. In `src/open/outq.rs`, `QueuesOf::push` and `ReaderOf::wire` retain that order across chunks and rank epochs. `wire_fwd_edges` drains those queues in ascending byte order. Thus an equivalent enumeration of native forward wiring events sorts by final byte, then destination retained rank. The contiguous `edges[dst..dst+span]` passed to `wire` identifies the *source slots* of the forward edges being filled. The destination of each forward edge comes from its queue. This distinction matters when charging out-of-order delivery within a byte bucket.
