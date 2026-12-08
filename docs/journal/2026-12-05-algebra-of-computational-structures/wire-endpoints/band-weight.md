# Open already has a place for the arriving word's weight

**Checked result.** All 827,858 native bands on the 233 Wikidata Open blocks
can carry their actual word length in the existing 64-bit band access while
preserving the exact native code and both rank fields. This transports the
length of the new word. A nonempty left or right fragment still needs its
accumulated weight. The ledger for the frozen scalar schedule continues to
charge its original per-word dictionary lookups.

**Cited pins.** M = `4bc2911318a28685447596a3821b20ef052fb8af` is the entry
master. J = `docs/journal/2026-12-05-algebra-of-computational-structures`.
The alias-inclusive Rust census is at M:
`research/explorations/knuth-dictionary-canonicity/{README.md,census.patch,data/wikidata-dict-census.tsv}`.
It instrumented `1f1083a072e01fb0acadbf7d3b203788c9e55ca4`. That pin and M
have byte-identical `src/open/endpoint.rs` (blob `ecd1457c45ad05a03d768cfb4925b9bf7b4a3fc5`).
The corpus and current wire mapping are in the companion `extract-basis.md`.

**Cited closest operations.** M:`src/open.rs::Band` already packs two ranks
and an actual code into one u64. M:`research/composition-probes/inverse-lf-open-wiring/RESULTS.md`
also prices packed active-band state, under a different arrival order and
consumer. M:J/group-ranking/census-receipt.md charges each arrival for a real
length lookup. The distinction here is to keep that length between the native
band writer and reader, consuming field width already available at the same
address. No performance result for another packed band is used as its price.

**Checked at the writing site.** M:`src/open/endpoint.rs::induced_with` loads
a node's word handle before appending each band. Handle zero spells only the
terminal byte. Otherwise its high handle bits give the height of the word before
the terminal. A saturated grade (1023) gets its exact height from `Elim::len`.
The present code computes that height for statistics, then gets the native code
and appends `Band::new(end, dst, code)`. Height plus one is the byte length.
The packed band currently retains only end, dst and code. The two additional
construction routes also have the height at band production. The tracing
constructor uses the difference between the current spelling size and its
recorded start in M:`src/open.rs::Kernel::trace`. The optional endpoint redesign
stores the short height or an explicit long height in its u128 handle in
M:`src/open/endpoint.rs::induced_redesigned`. Its stats extraction is test/census
gated. The whole-block counts here concern the shipped induced route.

**Proved encoding.** Take the block's already known retained count m and
`b = max(1, bit_length(m-1))`, as in M:`src/open.rs::finish_with`.
A band is nonempty, hence both end−1 and dst lie in [0,m). Store, from low
bits upward, end−1 in b bits, dst in b, the *actual native code* in 31−b,
and height in 33−b. These widths add to 64. If the values fit, masking and
shifting recover all four values exactly. This leaves the forward edge code
and destination untouched. The code condition is exactly the code-width
condition of M:`src/open/lanes.rs::fits`. The height condition is independent.

**Checked on both recorded inputs.** In the native census, `codes` means
`kernel.lens.len()-256`. Insertions allocate consecutive IDs beginning at 256
and return them for that band. Consequently 255+`codes` is the greatest
minted ID, including aliases. Counting distinct byte strings instead would
undercount the native IDs. `band_weight.py` matches every one-based Rust block
ID, pre-RLE1 extent and band count to M:J/row-wiring/cost/by-block.tsv and
M:J/return-word-routing/open-word-counts.tsv. The latter's `max_word` is the
maximum actual spelling length at a retained return. The checker round-trips
the joint extreme fields even if a given block's maximum word and code belong
to different bands. Running `python3 band_weight.py` beside this note reproduces
`band-weight.tsv`.

| Checked layout | Blocks that fit throughout | Their distinct bands | Their distinct events |
|---|---:|---:|---:|
| 20-bit end, 20-bit dst, 12-bit code, 12-bit height | 231 | 818,927 | 26,306,421 |
| b-bit end−1, b-bit dst, (31−b)-bit code, (33−b)-bit height | 233 | 827,858 | 26,567,581 |

**Checked failure and margins.** The first layout fails on blocks 054 and
377, whose longest words are 8,693 and 7,173 bytes. The second uses b from
16 to 18 and leaves at least 15 height bits on every block. Actual native code
IDs top out at 1,711 (block 268). This follow-up used existing public corpus
ledgers and a previously published code-count bound. Its two layouts are an
exhaustive fit check, not a held-out performance prediction.

**Proved handling of an oversized field.** Compute b once the retained count
is known and before building bands. Attempt compact encoding as each band is
created. Test that code and height fit *before* packing. On the first failure,
decode the already built prefix in place and rewrite each entry with the
stock `Band::new(end,dst,code)`, switch the block to ordinary format, and
write the current and subsequent bands in ordinary format. A prefix of j entries
costs 8j bytes of reads and 8j bytes of writes. Such a block can take the
existing unmodified forward/XOR wire and walk. The per-band checks, packing
arithmetic and block format decision still cost work on a success. Check the
four-lane gate at its usual point; a route using stock accessors must convert
any still-compact prefix before handing it to them. No table-wide preflight
or post hoc discovery of a code ID is needed. M:`src/open.rs::finish_with`
and M:`src/open/lanes.rs::fits` determine the production gates.

**Proved access increment; hardware unknown.** On the all-fit forward route
the length uses the very same 8-byte store that wrote the band and the very
same 8-byte band read in each queued band / nonqueued intersection. No weight
sidecar, additional band entry, code renumbering or scatter is required. The
nonqueued preceding-end access can still extract just the end field. There
is no length lookup at the arrival itself. Against the specified scalar
schedule this removes the event's one lens-byte read and its two long-word
field reads when applicable (160,930,580 logical B over x4 for these inputs).
If the compiler had eliminated unused statistics, materializing a saturated
height can add up to two u32 rule reads *per such band* at band creation in
the default route. Even charging that to every band gives at most 26,491,456
logical B on x4. Neither number prices fragment-weight reads, compaction or
movement of codes into output order.

**Conjectured physical consequence.** With identical band array placement
and traversal, the additional DRAM bytes for the isolated band array itself
are estimated at zero. Rule rereads, changed arithmetic, register pressure
and other pipeline traffic can change total DRAM and elapsed time in either
direction. No whole-decoder time saving or DRAM delta has been measured.
The format has been checked algebraically and against the ledgers. No decoder
implementation or malformed-stream equivalence test of this format has run.
