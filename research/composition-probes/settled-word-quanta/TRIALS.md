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
