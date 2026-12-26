# First implementation pair

The paper selection is pinned at a246ff3df. Both implementations are in
[settled.rs](settled.rs) and [fold.rs](fold.rs), selected by a constant
64- or 128-byte first quantum. [stage.py](stage.py) applies the code in
scratch at the current control pin. No runtime switch selects between
timing arms. No changed or new unsafe Rust. Binary identity and feature
flags matter. The portable paths validate the mathematics. The paired
static builds enable the same AVX2, PCLMULQDQ, SSE4.1 and SSSE3 in the
control and candidates. They can use the public safe_arch 0.7.4 multiply,
pinned by checksum in the scratch lockfile. No decoder dependency,
MSRV or dispatch change in the production tree.

## Why the CRC matches for every byte string

Let P = x^32 + 0x04c11db7, B = x^8, and M(v) be the polynomial of the
bytes v in big-endian order. Use XOR for addition. For any initial CRC
state s and n-byte word w, a normal update is

```
u(s,w) = s B^n + x^32 M(w)                     (mod P).
```

The constant term of P is one. Multiplication by x is invertible modulo
P. This is all the inverse here requires. A folded value represents
s x^(-32). Its representative need not be reduced. Put in the unused
half of each selected final slot

```
h(w) = u(0,w) x^(-32) B^(-n) = M(w) B^(-n)     (mod P).
```

The first product of two reduced 32-bit factors has degree at most 62.
It fits the spare 64 bits. Adding h to the running folded value **before**
multiplying by B^n gives exactly the state after w. A shift of a
128-bit representative by B^k uses two products. Multiply its low
64 bits by B^k and its high half by B^(k+8) with the factors reduced.
XOR the products. Degree at most 94, so later shifts always fit.

**J129.** Interpret four 128-bit lanes from first to last as a single
512-bit polynomial. Advance each by the same exponent. A word w with
a following ordinary gap of 64q+r bytes contributes h(w) to lane 3.
Multiply all four lanes by B^(n+r), then XOR the first r gap bytes
right-justified in a 64-byte group. The masked prefix lies wholly
within w, including when r is zero. The q groups after that proceed
normally. Zero-extend the first gap prefix privately once per tile.
Perform one standard update from zero over the 64 resulting bytes.
By the invariant above it returns the correct state for the next tile.

**W65.** Maintain V relative to an epoch e at byte position p. The
running folded state is V B^(p−e). Add h(w) B^(-(p−e)) and advance p
by n. For an ordinary vector ending at q, add its polynomial times
B^(-(q−e)). Zero-extend the final partial vector on the left. Rebase by
a positive shift whenever the starting offset reaches 4096. Thus gap
factors need at most 8192 bytes of offset and jumps need at most
4095 + 16384. Restore the current position and perform one standard
update over the 16 resulting bytes to close the tile.

The all-ones initial state and final complement are applied exactly
once per block. Each ordinary tile with no actions calls the original
CRC update. CRC errors are decided by the unchanged block and stream
validators.

## Bounds and fallback

A successful Program has already validated the chase and completed
all RLE edits. The new producer touches only the high half of a LONG
descriptor. It never substitutes the unedited source for a final word.
Preparation rejects an unsupported LONG (>16,384), inconsistent storage
or a failed padding reservation. The original emitter ignores all
high halves of LONG slots and reads only the original start..end.
A partial preparation therefore has an exact fallback. Scalar or
restricted-kernel finish uses the original dispatch.

One initialized suffix of 111 bytes (J129) or 63 (W65) covers every
rounded source read. Interior overlaps can read another word in the
same tape. Any rounded copy whose last store would pass the assigned
destination uses its exact length. A 16-byte short store is similarly
bounded. The next committed byte overwrites any provisional byte, even
across zero-width words and pages. CRC reads only the exact completed
prefix and the next tile starts at its end. Page links and the number
of emitted codes are unchanged. Action storage is fixed at 510 × 8 or
760 × 8 bytes on the active stack, using the [overshoot proof](CAPACITY.md).
Offsets fit u32 by the 2n Program cap. A represented word fits u16.
A boundary or explicit slice failure returns None to the normal direct
route. The original error path retains responsibility for refusals.

## Replay

Use [the control recipe](CONTROL.md) first. Set SQ_DIR to an absolute
scratch path. The compiler is pinned and the normal locked crates plus
safe_arch 0.7.4 must be cached for offline compilation. SIMD test runs
require those instruction-set features. There are no timing commands.

```sh
p=research/composition-probes/settled-word-quanta
rustc --edition 2021 -O --test "$p/oracle.rs" -o "$SQ_DIR/oracle"
"$SQ_DIR/oracle" --test-threads=1
python3 "$p/lab.py" --chunk c07
python3 "$p/census.py" --corpus c07
python3 "$p/geometry.py" --split held > "$SQ_DIR/geom-held.json"
python3 "$p/geometry.py" --split c07 > "$SQ_DIR/geom-c07.json"
python3 "$p/stage.py" code
python3 "$p/check.py"
python3 "$p/check.py" --portable
python3 "$p/mutants.py"
python3 "$p/mutants.py" --test
python3 "$p/work.py"
```

The original c07 census reused the F2 binary. Its first-117 rollback
ID file is unnecessary for c07. Both paths produce the identical F0
page and row format. The raw c07 row digest agreed in D and J at
`5898db15bdf3d9c79c5e96a5876e4e9bdf511b004ba9fec976dffbb5c29dfc51`.
[Verification](verify.rs) checks every byte against the reframed
libbzip2 output, CRC against the bytewise oracle and plan, guard
bytes, notional bad output capacity, restricted kernels, candidate
positions, direct ten-worker pool and ordinary public call. The
[synthetic pages](edges.rs) force every width boundary and the full
action-array limit. [Mutations](mutants.py) include true re-framed
single blocks, original pointers, headers, block and stream CRCs,
bit positions, false magic, symbol maps, trees, selectors, truncation,
stream chains and arbitrary payload flips. Compare exact public
error kind, payload, block and bit across binaries plus direct refusal
and scalar diagnosis. A valid case must also match the ordinary decoder
byte for byte.

## F4 final receipt

The [12 verifier builds](results/f4/verifiers.jsonl) agree on all
[assigned blocks and public calls](results/f4/verified.txt). Each
arm's observed row file was byte-identical between D/J and static/
portable. The 8 candidate builds also all passed 237 synthetic
assignments apiece. The [case transcripts](results/f4/mutants.txt)
share one [raw diagnostic file](results/f4/cases.tsv), with 24
accepted cases, 401 errors, 402 direct refusals and 198 additional
budget queries. This includes both valid and damaged inputs. No
mismatch or layout-dependent fallback.

[Event counts](results/f4/work.json) from `work.py` agree with the
F0 plans and F1 event replay. Compare logical omitted bytes with
actual skipped source reads. Initial groups, partial groups and
dictionary CRCs still count. Multiply ratios include dictionary work.
A full reference x1 has 3,267,056 wide steps or 26,136,448 multiplies.

| Trial | Set | Actions | Logical omission | Fewer CRC output reads | Multiplies / stock | Dictionary seeded |
|---|---|---:|---:|---:|---:|---:|
| J129 | train | 203,531 | 53.63% | 45.38% | 56.89% | 2.89 MB |
| J129 | held | 195,199 | 49.64% | 41.48% | 60.96% | 3.07 MB |
| J129 | c07 | 241,703 | 15.92% | 13.30% | 87.67% | 3.10 MB |
| W65 | train | 327,364 | 64.34% | 62.24% | 42.80% | 3.42 MB |
| W65 | held | 334,021 | 61.77% | 59.51% | 45.79% | 3.69 MB |
| W65 | c07 | 555,114 | 24.54% | 23.25% | 79.39% | 4.67 MB |

The training multiply and output-read ratios and both held Wikidata
omissions met the forecasts. The distinct c07 W65 omission missed
the lower bound of 25%. On the complete 233 Programs, W65 reduced
reads from 209,691,304 to 82,023,308 bytes and multiplies to 11,575,700.
J129 used 118,604,733 bytes and 15,398,621 multiplies. The copies cost
extra stores. Training J129 writes 143.72 MB for 86.16 MB of LONG
payload. W65 writes 111.20 MB.

### Why both stop here

Build the unobserved copies with `stage.py code > "$SQ_DIR/aot-code.out"`
then run `machine.py`. [The machine-code paths](results/f4/machine.json)
are bound to [the matching arm hashes](results/f4/arms.jsonl). A
recurring short copy is 11 instructions in each control, with two
branches and no stack access. The candidates have 24 with four
branches and two stack reads. The width-table bound, duplicated
extension, both base spills and checked arithmetic for d+16 occur
even when a LONG is far away. Both fast copies have YMM stores and
the folds have PCLMUL. A terminal memcpy is allowed only off the
intended fast copy path.

Use `decision.py` for [the frozen budget test](results/f4/decision.json).
Only charge shorts away from *both* ends of a possible run, lower
bounded by max(0, fast shorts − 2 × (LONGs + pages)). Price additional
instructions at the issue unit minus the bounds premium already paid.
The training J129 paper allowance was 2.05 extra instructions D, 2.04 J.
W65 could afford 1.69 / 1.81. Both actually add thirteen.

| Trial | Split | D/J forecast or replay before short debit (ms) | D/J after short debit (ms) |
|---|---|---:|---:|
| J129 | train | +0.713 / +0.707 | −6.432 / −6.439 |
| J129 | held | +0.536 / +0.531 | −6.966 / −6.972 |
| W65 | train | +0.537 / +0.596 | −6.642 / −6.571 |
| W65 | held | +0.290 / +0.354 | −7.260 / −7.185 |

These are **modelled changes in x4 wall time**, positive for a saving.
The original W65 forecast was +0.534 / +0.592. Actual epoch counts
move its estimate slightly. J129 still ranked ahead as predicted.
Both predictions of positive paid margin miss the implementation
test. IPC, branch fusion and memory residency could change these
figures. No i9 run or speed claim. Keep both exact algebras available,
and investigate a way to discharge the same checks once per group.
