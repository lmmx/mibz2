# Independent reader comparison

Re-reading the late Persistent II checkpoint at f6c71f8d17e2b7fbe02fc374eeb78326b32c07b6
revealed an additional executable control beyond stock and paired gaps.
Use the exact patch and cite the pre-existing stale-successor observation
in [§248](https://github.com/lmmx/mibz2/blob/f6c71f8d17e2b7fbe02fc374eeb78326b32c07b6/research/foundations/checkpoint-20261215/record/248-eager.md).
The distinct changes here are terminal coordinate retirement and the
shared strict/tie splice. Preserve the original 40-round owned test.
No rerun or change to its verdict.

Separate supplementary comparison under the same total formulation
and time limits. Match §250's strongest stock setting, four workers plus
caller pinned to CPUs 0-3, fresh borrowed in-memory reader.
Every byte contributes to the same
blockwise LE64 sum with a byte tail. Reader creation, candidate search,
all checks, loan release, consumer and joins paid. No final Vec and no
glibc override on this contract. Use unmodified src from master pin,
its §248 fast.patch counterpart, a6, and a6 with the exact short
concatenation from fast.patch. Same native release settings for each,
one codegen unit, Rust 1.99.1, same driver. Check against every reference
byte in separate untimed calls and assert length, loan count and fold
on every timed pass. Route tape failures through the original fallback.
Examine changed exhaustion counts if needed. Also run a matched borrowed
sequential one-worker x1 diagnostic for the strength of the component.

Use 12 shuffled complete rounds x1, 24 x4, one excluded warm-up block,
one child decoding at a time. No authority to queue. Substantial further
transfer interest only for x4 ratio <=0.97, paired two-sided t interval on
log ratios below 1 vs both controls and all exactness checks. Report
the smaller differences and prior controls too. No tuning on these rows.
