# Which Cells next-slot reads are already ready?

**Exact alias certificate and untimed census; no faster kernel or speedup claim.**
The next-letter read can move ahead of the current cell's word construction and
slot stores when it reads a different slot from all three slot write destinations.
This is true on 99.9834% of text's unequal steps, but only 0.00322% of pattern's.
Unconditional hoisting is wrong: column `[1, 0, 0]`, primary 0 is a three-row
counterexample. Every observed alias changes the next slot's previous pointer.

The unchanged reference is `Kernel::induce_cells` in `examples/rauzy.rs`, digest
`eff14da07eef398780c7d95fe1b0cb0612715b0136b77dc98c8ed3f12fdf8545`.
The protocol was frozen at `47dd7b446`; source executed at `ae5cb770f`.
Raw observations, the first counterexample, exact commands, input/source hashes
and the available Rust 1.90.0 toolchain are in [data](data/). The repository pins
1.99.1; these are untimed structural checks, not comparable performance prices.

## Operation and proof

An unequal step finishes one letter and reads the previous letter in that order.
For `ra > rb` it reads `s = nb`; otherwise it reads `s = na`. That read obtains
the previous-slot offset (4 bytes), remaining width (4), word pair (8) and
other-order slot offset (8). Its address is known before the current cell's
word is made. The current implementation reads it after the cell stores because
that cell can itself be the next letter.

The certificate is `s != ts && s != bs && s != fresh`, with fresh `fb` when
`ra > rb`, `ft` otherwise. `can_overlap` is the safe executable predicate.

Under the original Cells representation invariants:

1. Each order occupies a disjoint region of 24-byte slots; every slot start is
   on that region's slot grid. The two orders, byte arena and rule region are
   disjoint. These are the pre-existing `slots`/`induce_cells` safety premises.
2. Between knowing s and reading it, the unequal-step branch writes only within
   slots ts, bs and fresh. Its word copies and rule stores are in the disjoint
   arena/rule regions. Prefetch hints do not write.
3. Therefore s different from the three destinations implies every byte of its
   complete slot is unchanged. Loading it early gives exactly the same four
   values as the existing post-store load. No speculative value is used on an
   alias, and equal steps are outside this certificate.

This proves a permitted ordering of one read relative to one step's work. It
does not break the whole induction's dependency chain or create SIMD lanes.
The candidate operation would **overlap**, not remove, the four-field slot read
with word materialisation and stores. It would add up to three address tests,
a branch/select, 24 bytes of live values and possible register spills. It must
keep the original late load on aliases. The fresh-slot test never fired here;
that observation alone is not permission to remove it.

## Checks and census

The build checks the reference digest and compiles its unchanged code (only
inner doc comments become ordinary comments for inclusion). The observation
method copies that function, adds safe before/after calls, and leaves every
original unsafe load, store, prefetch and control-flow operation unchanged.
Each probe snapshots 24 bytes before word construction and again immediately
before the original late read. Every certified snapshot is asserted unchanged.
This instrumentation adds traffic/counters and is unsuitable for timing.

For every case the full output is compared byte-for-byte with both unmodified
Cells and the independent Plain walk, and the original/observed return tuple
(word, marked length, step count) must match. The observed writer starts with
the complement of the oracle bytes, exposing incomplete writes. No parser or
production source is changed; malformed compressed streams are not a newly
qualified contract. The diagnostic accepts already decoded nonempty columns.

All 14,209 exhaustive cases pass: every primary for every binary column through
length 9 and ternary column through 6, including multicycle and periodic columns.
All 84 deterministic constant/periodic/run-heavy/seeded-arbitrary cases through
8192 pass. All 44 checked-in compressed guard blocks pass; scanner/MTF supplies
the column and primary index for this inverse-BWT check. No Wikidata was present.

| family | blocks | unequal steps | certified | changed aliases | certified / all steps |
|---|---:|---:|---:|---:|---:|
| text | 15 | 3,072,456 | 3,071,947 | 509 | 51.2971% |
| runs | 1 | 140,133 | 140,130 | 3 | 75.5650% |
| pattern | 22 | 2,699,988 | 87 | 2,699,901 | 0.00322% |
| random | 3 | 15,657 | 15,657 | 0 | 0.78286% |
| records | 3 | 7,627 | 7,626 | 1 | 0.31775% |

The denominator matters: random's unequal steps are all independent, but they
are under 0.8% of its steps. Text and runs offer broad legal overlap; pattern
offers almost none. Equal steps reload both letters via the outer loop and have
not been analysed by this certificate. The summary is reproducible with
`python3 research/synthesis/cells-next-slot-readiness/summarise.py`.

The first counterexample's next slot at offset 4432 changes its previous pointer
4432 → 4480, width 2 → 1, word descriptor and other-order slot 4120 → 4096.
Its complete before/after bytes are in `data/synthetic.log`. Thus even hoisting
only the next previous-pointer read is unsound without a guard. Across all
tested inputs, every alias changes that pointer; the other fields can stay
unchanged, so a width-only readiness check would miss some dependencies.

## What the evidence supports next

This supplies a constant-space readiness certificate, a small falsifier of
unconditional hoisting, and workload-specific counts. It supports a separate
guarded-load prototype inside the actual Cells step, with the snapshot read
used by the next iteration and no diagnostic counters. That future prototype
must pay the guard/live-register cost and compare actual complete Cells
construction plus writing against the unchanged reference; new/changed unsafe
code retains B5. It has not been implemented or priced here. The census cannot
justify a workstation queue entry, adoption, or a claim about existing PMU data.

The g2 receipt (#2927, `0ca2ebf`) shows exact labelled output but a slower
sequential eight-slot scheduler. The readiness receipt (`9eb2b551ef`) removes
repeated event evaluation/notifications, with the frozen full-grid verdict
UNRESOLVED_SHARED_VM_STABILITY. Neither measures this in-step load dependency.
The #2910 Cells counter recipe is already queued at `f2c24636`; its frozen rule,
tag and queue entry are untouched. No returned Cells receipt was present at the
supplied evidence snapshot `0b382e9d`. No physical run was requested here.

No duplicate joins, T91 interning, selective materialisation, g2 scheduling or
production code are changed. The bounded diagnostic is complete; prospective
speed/memory questions remain open, not failed and not established.

## Reproduce

Build the standalone crate with the available compiler override recorded in
`data/environment.json`, then run the binary with `--synthetic` or with the five
exact corpus paths recorded there. Redirect into a fresh directory so the
published raw observations remain immutable. The probe has no timing loop.
All new observation helpers use bounds-checked safe slices; the only unsafe
memory operations compiled are those of the pinned original kernel, unchanged.
