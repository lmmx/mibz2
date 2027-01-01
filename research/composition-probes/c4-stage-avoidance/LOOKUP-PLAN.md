# Frozen discriminator for the moved step

1 January 2027, 13:45 UTC. Written after the complete J ×4 count and
the first 232 D blocks, before any lookup code or timing. Conditional
on the full count agreeing. One diagnostic only.

The count gives 44,853,044 representative steps, 3,017,812 initial
strips, 1,472,040 families, 19,523,844 crossings and 105,473,568 thin
sites. The price from [the frozen screen](PRICE-FIRST.md) for the moved
form is **245.131 core ms saved favourable, 170.171 planning**, before
any unallocated cost. The cheap case has 24.035 million cycles left.
It can afford 0.2279 extra cycles per thin visit, or an increase from
6.5919 to 6.8197. A perfect 20-bit absolute target with 12-bit names
already fails at 239.579 core ms under free cap retirement. The
[19+13 correction](FORM.md) keeps all 928 blocks but needs an extra
dependent base lookup. Does its address path still fit?

## Unit and controls

Measure only eight interleaved dependent reads and u16 tag stores.
No work on a decoder or on grouped commands. Construct the query
inputs offline from **given** dense LF and the verified interval trace,
with perfect knowledge of terminal names and locations. Let r be the
rank of z in S, b its site in B, and r' the rank of the first S row
starting at f(z). The successor index permutation on r is r → r'.

* F follows its inverse, the compact forward direction. This is the
  anchor for the release orientation. No stock timing claim.
* R follows r → r' on compact ranks. R/F isolates orientation.
* A follows b → f(z) on the absolute B coordinates with free base
  addition ahead of time. A/R isolates the sparse layout.
* M follows the same sites from the ordinal and a 13-bit name. The
  correction is C[terminal letter] indexed by that name. M/A tests
  the dependent correction. **M/F is the primary total comparison.**

Give F, R and A a 20-bit direct address and the same 12-bit tag store
kernel. Use low 12 tag bits even on the 12 over-cap ×4 blocks. That
control deliberately discards information and cannot decode. M stores
all 13 bits and has its 19-bit ordinal. A, R and M must agree on every
low 12-bit tag and all corresponding destinations. Check F on its own
inverse order and M on full tags. All four use the same aligned-by-
allocation, reusable power-of-two 2^20-slot safe table, one reusable
u16 buffer and eight evenly spaced starts. Touch every active record
before entering the timed loop. Walk 8 floor(m/8) sites. No builds,
allocation, page faults by design, segment joins, retries, checksums,
CRC, output ownership, real strip discovery, mapping or pair formation
inside this timing. Report any violations. Favourable omitted work is
still owed. No unsafe code.

## Contract and interpretation

* VM, one worker pinned to logical CPU 2. Rust 1.99.1, release opt 3,
  one codegen unit, fat LTO and line tables. D and J differ only by
  the two frozen branch alignment arguments. Capture executable and
  hot loop hashes, assembly, topology and clock. Verify input witnesses
  against each layout. All 232 distinct ×1 rank blocks once per round,
  then the independent 136 h06 rank blocks as a guard. No training or
  multiplication of precision by the four identical copies. Require
  both corpora to fit M. If a cap fails use only fully comparable blocks
  and report the missing work explicitly. Never time an invalid arm.
* One warm-up and 16 measured rounds per layout and corpus. Interleave
  at the block level with the four balanced orders FRMA, RAFM, AMRF,
  MFAR, rotated by round and block. Reverse block order every second
  round. One D process then one J process for primary, reverse for
  guard. Time single active sweeps with monotonic Instant, retaining
  all rows, including warm-ups and outliers. No trimming or retries on
  noise. Check every tape and endpoint outside timing. Technical failures
  must be preserved and corrected explicitly.
* Sum elapsed ns within round per arm. Report geometric mean paired
  ratios and two-sided 95% log-t intervals over **rounds** in each
  layout. Report raw times and order strata. The intervals describe
  repeatability on this VM. They do not include transfer uncertainty.
  A comparison with incomparable outputs or non-equivalent direct
  loops is unusable.
* At a hypothetical share q of the released chase subject to the ratio,
  the favourable allowance is q × (M/F − 1) ≤ **0.034569**.
  Show q = 1, 1/2 and 1/4 and the break-even share. Full share screens
  the matched operation, not a measurement of the fraction on physical
  hardware. A lower bound above 1.13828 in both layouts exhausts the
  margin even at one quarter share. If both upper bounds fit 1.03457,
  the lookup survives this screen only. Otherwise unresolved. Neither
  a VM ratio nor passing this gate proves a workstation effect. No
  implementation unless the entire planning case can be funded with
  defensible prices, including paid discovery, terminal mapping, exact
  length, expansion, scratch, fallback and exposure. No arm selection
  from guard data or subsequent timing round.
