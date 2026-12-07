# Independent safety and transfer review of #2398

Reviewed candidate: `bb923006952dff2b007d4e68684ea830766f2f81`,
`research/direct-mtf-rolling-slab-open`, against its preserved registration and source.
This review does not change the frozen research verdicts or constitute a physical run.

## B5/B6 disposition: HOLD

`src/direct_mtf.rs:764-766` reserves `max_len - ll.capacity()` before raw writes
in `flush_chunk_column_avx2`. `Vec::reserve(additional)` guarantees
`capacity >= len + additional`, not `old_capacity + additional`.
The assertion in `B5_SAFETY.md` section 2.6 is therefore false for reused scratch.
`DirectMtfScratch::reset_block` clears length and retains capacity; scratch is
explicitly reused across blocks, and its public `ll` can also hold such a state.

The safe, standalone `reserve-witness.rs` reproduces the exact reserve logic
with length 0, capacity 100,000 and next block limit 200,000. Reserve leaves
capacity at 100,000. A chunk beginning with literal 2, sixteen RUNB symbols
(value 1), then literal 2 produces an in-word run total of 131,071 at span 17.
That satisfies both `MAX_RUN_SYMS + 1` and the 200,000-row block bound, but the
raw `write_bytes` at line 813 would exceed this allocation by 31,071 bytes.
The witness deliberately performs no unchecked write and is not a complete
compressed-stream reproducer. It establishes the broken allocation invariant
and the insufficient write guards without executing undefined behaviour.

Reproduced with rustc 1.99.1 (58cf8f9c3); output is in `reserve-witness.txt`:

```sh
rustc research/composition-probes/direct-mtf-rolling-slab-open/review/reserve-witness.rs -o /tmp/reserve-witness
/tmp/reserve-witness
```

The smallest repair is a length-relative reserve (`max_len - ll.len()`, under
an established `ll.len() <= max_len` invariant), before taking the raw pointer.
Audit the analogous safe reserve at line 465 for the same mistaken premise.
Add an actual reused-scratch/mixed-block-size regression, including a long
in-chunk run, and show that a mutation restoring the old expression is caught.
Update the safety argument and rerun affected differential/fuzz tests. The
independent reviewer must verify the repaired exact pin before closing the flag.

B5 completeness is also unresolved: `B5_SAFETY.md` labels differential and
boundary inputs as “Mutation & sanitizer / Miri scope”, but the submitted record
contains no Miri result or recorded killed implementation mutation for this raw
write path. Boundary fixtures are not, by themselves, mutation testing. Supply
actual commands, coverage and outcomes; do not relabel a scalar-only Miri pass
as coverage of the unchecked AVX2 writes. This is an incomplete review, not a
claim that every other unsafe site has passed.

PR #2404 repairs the same reserve defect in other research modules, including
`direct-mtf-openlf-reverse-simd`. Its observed file list does not include this
rolling-slab copy. Reuse that established repair/test approach; do not assume
its fix covers this candidate. No changes are requested to production `src/`.

## End-to-end wall-time disposition: physical transfer remains unknown

The headline 1T `0.9667x / 1007.6 MB/s` result in Track B is explicitly timed
with `CLOCK_THREAD_CPUTIME_ID` in `data/track_b_jcc32_cold64m.tsv`. It is a CPU
service improvement and CPU-derived throughput, not established elapsed-wall
throughput. Its confidence intervals describe that CPU measurement. The
2T `data/par2_jcc32.tsv` includes wall measurements, but reports substantial
jitter and no consistent wall win for the overlapped path over the matched
upfront research baseline. No physical i9 result exists for this exact candidate.
PERFORMANCE-POLICY section 2c requires the eventual handoff to lead with those
facts, retaining the credible CPU/working-set findings as diagnostics.

After safety repair, preserve the pure-safe CoDense subset and compare its
source/performance inputs with the already held `composition-i9-transfer-screen`
for #2391/#2392 before requesting additional workstation time. That existing
screen owns queue preparation and its own exact probes; this review neither
extends its scope nor declares its results applicable to #2398. Reuse its
reviewed paired elapsed-wall harness if compatible, or register a distinct
bounded matched-base screen before substantial production porting. Keep
4/8/12-thread scaling coverage and affected text/guards; retain the known
records/random costs of ColumnDirect. Queue only a repaired, frozen, reviewed,
green exact pin. No extra physical run or owner approval is requested here.
