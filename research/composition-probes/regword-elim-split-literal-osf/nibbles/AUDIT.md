# Independent review of the inherited packed controls

## Scope

The recovery reviewer did not implement the unsafe modules. I read the three
unsafe implementations and their actual private callers at the #3482 pin
2daca626b2a01f608f149b0702f7b6049d94fd76. These files are unchanged here.
My additions are the replay, fault injection, measurements and new safe
representations. This B5 review concerns the research overlays in this PR,
including the mechanically timer-stripped form of V4. A change to unsafe
code, target assumptions or callers requires rechecking the proof. This
cannot authorize a port.

## Access arguments and adversarial cases

* Only x86-64 after `is_x86_feature_detected!("avx2")` can reach the AVX2
  functions. The two unaligned 32-byte loads cover the initialized
  `[u16; 32]` in two halves. The packed high-byte test, lane permutation
  and restriction to the valid prefix leave bits only at positions having
  a nonliteral. Extracting a set bit with trailing zeros gives an index
  below 32. No loop reads a sentinel as a word. The last partial quantum
  has length 1 to 32. Each batch has been completely initialized.
* DualPageV2 calls its extractor with a 32-byte mutable slice. Each of
  the 14 quanta starts after the masks in a 512-byte page, ending by
  byte 504. One word buffer has room for every bit. The only unchecked
  source index is the set bit just proved in range. Allocation bounds,
  copying the words to their pages and replay are checked Rust.
* V3 and V4 use the page count bounded by the minimum of output capacity
  divided by page size, dead-link bytes divided by page size, and the
  available IDs below the sentinel. Page ID allocation appends to each
  metadata array in lockstep. A tail or next ID is either absent or
  drawn from these successful allocations. Reallocation invalidates no
  live pointer into the arrays. Their unchecked metadata updates index
  existing entries. Payload pointers refer to a separate, already
  resized output slice. The link successor itself uses checked indexed
  access with refusal, even during speculation past the anchor.
* A record needs 36 plus twice the population of a 32-bit mask, at most
  100 bytes. Both 512 and 1024 in the private V3 callers admit a first
  record. V3's generic page size is **only justified at those two
  instantiations**. Do not generalize it to an arbitrary const parameter,
  particularly below 100, where a fresh page could be too small.
  Subsequent records are checked before the unaligned mask, literal and
  sparse word stores. These page sizes also bound the 16-bit size field
  and the 8-bit count. At most 28 quanta contribute at most 512 each to
  the u16 page bound.
* V4 reserves 16 bytes even on a full 1024-byte page. All four
  unaligned 16-byte stores can therefore start at the current end of
  the sparse list, including when the last group is empty. Earlier
  overlap is overwritten in order. Each lookup uses a masked byte,
  with a 16-byte aligned table and 16-byte stride. The initialized
  `LUT8` shuffle entries select two bytes per set bit in order. The
  distances advanced are the four popcounts, independent of the
  speculative stores.
* V4's fast spell obtains disjoint destination and page slices with
  `split_at_mut`. A mask, 32 literal bytes and all its sparse words fit
  the initialized record. An unaligned 16-byte literal copy can start
  at the last literal. A second copy requires a run over 16 and thus
  also starts within that region. Reads stay below record end plus 16.
  A 32-byte all-literal copy begins at the first literal. No page ever
  crosses the padding reserved above. Dictionary lookup is checked.
* For the internal dictionaries, short widths are 1 through 16 and
  LONG slots name valid slices outside the output. This is a necessary
  invariant of those callers, including after malformed block input.
  The budget counts literals once and all other entries at 16 bytes.
  Between LONGs the total cursor advance is at most that bound. Even a
  32-byte store for a short tail fits the extra 32 bytes reserved below
  the unread pages. Before committing each LONG the writer checks the
  entire new end plus the full bound and slack anew. Where a check
  fails, the pending word and unused pages are replayed by checked Rust.
  The block and dictionary limits keep all sums far below usize overflow
  on x86-64. Pointer copies source disjoint page, slot or spelling
  slices. The pointer paths end before evacuation and any resizing.
* Refusal is confined to conditions checked before link reuse, with the
  replaced anchors restored first. In phase two, evacuation uses dead
  storage. On reaching the end of the cycle, clamp or repeat rather than
  returning to a caller expecting original links. I specifically tested
  short and long cycle output because of the earlier #3237 failure mode.

## Independent executable challenges

`audit.rs` builds random cycle permutations and literal, short, LONG,
all-word and all-literal quanta, and computes the expected bytes without
these walkers. It uses block-length and dictionary constraints from the
internal calling convention. Each refusal must retain all links. Reusing
the arena challenges stale page metadata. The 160 cases seeded
`7edec016abe11417` accepted `[136, 160, 139, 139, 136, 160, 139]`
in the source's order. Every accepted result was byte-exact.
`mutants.py` separately zeros each AVX2 literal store and suppresses the
V4 fast all-literal copy in four throwaway copies under `target`.
All four were detected in case 0 in the intended arm (0, 1, 3, 3).

The older unfinished confirmation workspace at the recovery pin passed
250 library tests with six ignored and no failure. That is a separate
check on the original `confirm_ord_packed` composition. The 0.5.31
`pq` control uses only the timer-stripped V4 component. Its ten-thread
public result agreed with stock on all 26 cases in
[data/guards-base.tsv](data/guards-base.tsv), including truncation,
bit damage and both CRC kinds with block and bit positions.

### Reproduction

Run in a checkout of this research branch with the Rust pin and populated
Cargo cache. For the original confirmation workspace, run the first two
commands at the original #3482 tree.

```sh
d=research/composition-probes/regword-elim-split-literal-osf/nibbles
python3 "$d/../stage_confirm.py"
cargo test --offline -j1 -p confirm_ord_packed --manifest-path target/regword-stage/confirm/Cargo.toml --lib -- --test-threads=1
rustc --edition=2021 -O "$d/audit.rs" -o target/audit
target/audit
python3 "$d/mutants.py"
mkdir -p target/audit-crate
cat >target/audit-crate/Cargo.toml <<EOF
[package]
name="mibz2-audit"
version="0.1.0"
edition="2021"
[[bin]]
name="audit"
path="../../$d/audit.rs"
EOF
RUSTFLAGS="-Ctarget-feature=+avx2" MIRIFLAGS="-Zmiri-strict-provenance" cargo +nightly miri run --manifest-path target/audit-crate/Cargo.toml --offline
```

### Verdict on the inherited research code

Strict-provenance Miri completed on x86-64 with AVX2 enabled, Miri
0.1.0 / nightly 2c3183f9cef74f42992e26affac98c07c2e24ac2. Its smaller
one-case run took all four AVX2 paths, including both V3 sizes and
V4's pointer writer, and matched the independent cycle output. The
three safe controls run only in the full native test. Together with
the review and fault checks above, I found no unresolved unsafe
access in these exact internal instantiations. A production transfer
would need its own proof of callers and instrumentation removal. Pin
the V3 sizes or enforce their bounds explicitly before any reuse.
