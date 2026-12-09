# Recovering the two native edge orders

**Cited.** M is the entry master `4bc2911318a28685447596a3821b20ef052fb8af`.
J is `docs/journal/2026-12-05-algebra-of-computational-structures`.
Paths marked M refer to that commit. The input manifest and twelve byte windows
are at `a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a:windows/wikidata-20261019/`.
The two extractor source files sit beside this note in the result commit.

**Checked on the recovered corpus.** M:J/assembly-checks/assembly_open_prepare.py
checked each window hash, decompressed and CRC-checked each single-block stream
with Python's libbz2, and checked the reconstructed corpus hash
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
The 431 recovered blocks include the 233 names in
M:J/return-word-routing/open-word-counts.tsv. For each of those names
`extract_events.cpp` uses the exact `record()` from M:J/group-ranking/group_census.cpp
and `original_column()` and `rle1()` from M:J/assembly-checks/assembly_open_census.cpp.
It decodes the actual last column, builds stable dense FL, and follows the marked
lap. It checks each emitted byte against the reference pre-RLE1 text, checks that
the first return to the marked row closes the complete lap, checks the retained
and spelling counts against the prior ledger, expands the reference pre-RLE1
back to the libbz2 bytes and recomputes the stored bzip2 block CRC.
All 233 traces were generated successfully with GCC 14.2.0 and Python 3.12.16.
The aggregate trace manifest hash below covers names and contents.

**Proved from the event definition and current source.** A returned word from
retained rank `u` ends at retained rank `v`, and its last byte is the BWT
last-column byte at the arriving row `v`. In queued wiring the first pass
appends each retained rank to that byte's queue in increasing row order.
`wire_fwd_edges` drains the queues in increasing byte order. For each band
it writes the next queued ranks with one common code into consecutive **source
slots** beginning at `b.dst()`. Thus queued event order is lexicographic in
`(last byte, v)`. Global monotonicity in the source address does not follow.
In the nonqueued branch `each_run` rescans records in row order and `j`
advances once per retained row, making the event order increasing `v=j`.
Each byte's cursor consumes the same band stream and the same next target
as it would in queued wiring. Neither derivation needs an ordering assumption
on the contracted map. [M:src/open.rs](https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/src/open.rs)
and [M:src/open/outq.rs](https://github.com/lmmx/mibz2/blob/4bc2911318a28685447596a3821b20ef052fb8af/src/open/outq.rs).

**Cited independently checked bridge.** M:J/row-wiring/cost/{README.md,audit.py,check.rs,by-block.tsv}
records an instrumented comparison of both actual Rust constructors on all 233
blocks at `1bd18fe41251f8a65ab1bb5f1e3752c9e8f38a4b`. It checked every
packing's source, destination and every spelling byte against an independent
dense FL, required four-lane eligibility, compared the two complete edge and
spelling representations, and compared Open/fallback bytes on all 431 blocks
to libbz2. **Checked here by comparing source slices between that pin and M.**
`finish`/`finish_with` including the nonqueued wire, `wire_fwd_edges`,
`ReaderOf::wire`, `wire_fwd_slow`, `fill_fwd_overlap` and `lanes::fits`
are byte-identical. The queued first pass has changed, including the usable
capacity/stride from 512/512 to 1008/1024. Its rank append and epoch rebuild
still preserve per-byte arrival order. The historical Rust audit was not rerun.

**Checked implementation boundary.** The trace format consists of little-endian
u32 `m, mark`, then `m` triples `(u,v,spelling_byte_length)` in queued order.
Row order is the permutation obtained by indexing these records by `v` in
the verifier. Neither constructor builds this trace or sorts it. Native code
IDs can alias the same spelling. Only the actual length of its bytes is exported,
and transient canonical string IDs in the dense recorder are discarded.
M:J/recovering-open-returns-from-incoming-words.md cites the native alias census.
The trace never certifies a paid lookup of a word's length or emits its code.

**Checked accounting boundary.** One record represents one distinct logical
edge. M:src/open/outq.rs::fill_fwd_overlap may physically reread rank lanes
and rewrite edge slots in its overlapping SIMD tails. A join is not idempotent
and must run once per distinct edge. The guarded queue writer can write 32
bytes for fewer than sixteen retained ranks. Logical payload, machine accesses
and memory-controller traffic are distinct. M:J/row-wiring/cost/by-block.tsv
gives the source band and nonqueued intersection counts for each input.
The production `Band` contains end, beginning of the source slice, and code.
Spelling length remains to be obtained, but one lookup can serve an entire
band in queued order or one intersection in nonqueued order. M:src/open.rs
and M:src/open/outq.rs establish these layouts.

**Checked reproduction.** From a checkout containing this journal contribution,
choose a fresh scratch directory W, then run:

```sh
J=docs/journal/2026-12-05-algebra-of-computational-structures
git fetch origin a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows/wikidata-20261019 | tar -x -C "$W"
python3 "$J/assembly-checks/assembly_open_prepare.py" "$W/windows/wikidata-20261019" "$W/blocks"
sh "$J/wire-endpoints/extract_build.sh" "$W/build"
"$W/build/extract_events" "$J/return-word-routing/open-word-counts.tsv" "$W/blocks" "$W/traces"
(cd "$W/traces" && LC_ALL=C sha256sum *.wire | sha256sum)
```

**Checked expected.** The SHA-256 of the GNU sha256sum manifest in filename order
is `e834b7f6dd82520142a3bee60d97c3757fa9335deb1b70a5814ea4642605c486`.
