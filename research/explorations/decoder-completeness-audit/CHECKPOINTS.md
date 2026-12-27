# External evidence · 2026-12-27 UTC

## Anneal

I inspected the trial at
[c0ead177d9d876f5e3b97d5b10f100faf3d9ad42](https://github.com/lmmx/mibz2/tree/c0ead177d9d876f5e3b97d5b10f100faf3d9ad42/research/explorations/elimination-chain-production/anneal).
This is **later** than the 11-body receipt in
[the trial journal](../../../docs/journal/2026-12-19-anneal-trial.md).
Use the commit, not the moving branch name.

```sh
git fetch --no-tags origin c0ead177d9d876f5e3b97d5b10f100faf3d9ad42
python3 research/explorations/decoder-completeness-audit/receipt.py
```

The JSON SHA-256 is 9f031a35a61df34ab000e97476e4b4bed6aa62899231947fe3127ffa191d5e11.
The script compares the recorded digests with the trial Rust source, all
eight project Lean files and the baseline mirror. The identical mirror has
SHA-256 15228800904b040890710bc9dbe469022c8d2a16228664839a668c596a133070.
The receipt reports selected_unit_verified, 18 bodies including
eliminate_narrow_raw, empty taint and sorry lists, con-ron replay of 8,104
declarations. These are reported receipts. I checked binding and statement,
without replaying MIR verification.

* In proof/Spec.lean:249–275 ArenaRepresentsWordIET includes well-formedness,
  positive in-bounds active labels, both linked orders, decoded tape and
  logical width m+left. It does **not** identify the input with an LF
  permutation or establish the primary, terminal or queue semantics.
* At 694–743 elimLoopBridgePost is in property. It assumes valid entry,
  distinct allocations, limits, arena/tape/word/list invariants and a
  flushed relation. The conclusion exhibits a returned BehaviorV2.
  Only a false failure flag guarantees zero remaining and representation
  of the mirror result. It does not rule out refusal, prove successful
  restart, or by itself quantify over every deployed execution.
* AnnealBridge.toWordIET_step and toWordIET_elimToWidth transport the
  one-based mirror under well-formedness. mirror_step_represents and
  mirror_elimToWidth_represents additionally need the semantic representation,
  the loop corollary also positive words. Even ofColumn must be renumbered
  before using the mirror. Audit.mirror_read demonstrates the stronger
  represented-state interface with a surviving mark. For terminals use
  toWordIET_elimToWidth and the weighted result instead.
* The trial source digest is 14b74214875b7e4e9da677f0527df7c7ec1e75a74338ea39a993c46b0e3cab08.
  The receipt assumes faithful compiler capture and an experimental little-endian
  profile with no aliasing model. Source-to-deployed-binary correspondence is
  explicitly deferred. The baseline has no eliminate_narrow_raw in src.
  No equivalence to the shipped dispatch, batched loop, sealing or retry
  follows from byte equality of the Lean mirror.

## Concurrent reference work

I used origin refs and read-only blob inspection. A hold describes intended
work. A released hold is also insufficient evidence of a proof. The following
checkpoint names were obtained from the leases, including superseded ones,
under `research/lean-bzip2-`.

| Area | Challenge to apply to an actual checkpoint |
|---|---|
| frontend | Excise EOB suffixes, check 18,003 selectors, partial final group, byte padding, randomised flag and final primary bound. Equality of a code table is weaker than cursor and error agreement. |
| backend, inversion-engines, inversion-routes | Exercise AB at either origin, ABA and a tied AA origin. Establish a successful alternate route without assuming the column is in the encoder image. |
| cells-lanes-coop | Require a proof that cuts follow links and assemble only the marked cycle. A supplied correct itinerary eliminates the scheduling question by assumption. |
| rle1-crc, backend-rle1-crc, interval-rle-settlement | Require exact count consumption at seams, dangling quartet rejection and clipping before settlement. Separate correctly computing a checksum from inferring the bytes from it. |
| parallel-streams, parallel-placement | Test the nested valid block, footer failure after writing, unequal lengths and rejection after an accepted prefix. List equality for preordered jobs alone does not suffice. |

At 10:16 the query below returned no research heads. At 10:25 the
backend head below was published. I assign no theorem credit to holds.

```sh
git ls-remote --heads origin 'refs/heads/research/lean-bzip2-*'
```

### Backend published at 10:21

I fetched [5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3](https://github.com/lmmx/mibz2/tree/5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3/research/lean-bwt/LeanBwt/BackEnd)
by object ID and built the unchanged Error.lean and Rle1.lean against the
pinned dependencies. This commit adds those two files only. Both compiled
with warnings treated as errors. [BackendCheck.lean](BackendCheck.lean)
imports them in isolation. All its printed axiom lists were subsets of
propext, Classical.choice and Quot.sound. From the root after run.sh

```sh
git fetch --no-tags origin 5ce36cdb1ccc39c189e7a67f42c7017cbae58cb3
research/explorations/decoder-completeness-audit/backend.sh
```

**Credit.** Error.lean proves header level bounds and valid BZh construction.
Rle1.lean proves scalar suffix decoding, run finding including error agreement,
exact length given successful find and decode, an in-place list transformation,
saturating chunk semantics, a list seam lemma and a constructive encoder
round trip. In particular `unrleInPlace_eq_unrle` is a nontrivial equality
over all byte lists. The length theorem at line 383 is
`planLength_eq_unrle_length`, not the header's `plan_length_eq`.
There is no declaration `planRle1`. My `Audit.Backend.agree` connects the
reference to the older `unrleList` for all lists of UInt8 by mapping bytes
to naturals and errors to none. This extends the checked RLE edge of the DAG.

**Where the conclusions stop.**

* **Requests.** Rle1.lean:934 proves take/drop and spacing preservation.
  At 1079 the sum of chunk sizes need only be **at least** the output
  length. This is sufficient for the saturating list operation. Rust
  `Expand::fill_next` also reports failure if the destination is longer
  than the remaining output. Request [2] on [65] returns [65] in Lean.
  The exact Rust source at rle.rs:327,434–489, compiled separately because
  the type is private, returns false and leaves [41,cc] in hex.
  `Audit.Backend.fit` proves that every request yields the requested
  length iff their sum fits the remainder. `exact_requests` proves that
  full requests **and** whole-output equality hold iff their sum equals
  the decoded length, given a successful plan and decode. Partial writes
  and an incorrect return flag remain possible in an implementation
  until a refinement proof excludes them.
* **Restart.** Rust rle.rs:349–416 uses a different branch if shift > n.
  The checkpoint at 550 implements the shifted transform without that
  branch, width bounds or tiled CRC. The first complete group can already
  separate the control flows. For [65,65,65,65,7] n is five and shift is
  six. At count six shift is exactly five. `shift_refusal` checks the
  arithmetic and the eleven-byte result at seven. Whole Rust and libbz2
  decode both fixtures correctly. Which production caller enters the
  routine is a separate question.
* **State on errors.** The result type omits the output buffer on error.
  The public Rust scalar routine accepts a pre-existing vector and appends.
  With an empty destination and input BAAAA it returns RunUnfinished
  leaving B. No partial output can be recovered from the Lean error alone.
  This is relevant to scratch reuse, without implying public exposure.
  DecodeError also uses optional naturals for Rust u64 locations and a
  string for the I/O error kind. The matching variant list supplies
  neither the representation relation nor first-error selection.
* **Encoding.** Rle1.lean:1310 caps a run at 259. `unrle_rle1Encode` proves
  a left inverse. Equality with libbzip2's encoder would be stronger.
  `encode256` computes the pre-BWT bytes 41414141fc for 256 copies of A.
  Reading the compressed output of bzip2 1.0.8 via the direct route probe
  gives 41414141fb41. At 259 copies it gives 41414141fb4141414100.
  Rust and libbz2 accept both run conventions.
* **Seams.** `cross_seam_bits` is a correct identity on two arbitrary
  masks. `hasRle1Quartet_append` decomposes the byte-list predicate.
  Relating the actual masks, input windows, first and last partial
  regions and any CRC prefix to that predicate is still required.

## Separate older witness branch

At [7271eb73](https://github.com/lmmx/mibz2/blob/7271eb73d0847b17bae19adabd93345d6aa18ff1/research/lean-bwt/LeanBwt/Counterexample/Witnesses.lean)
(20 December), I rebuilt SmallDec and Witnesses over the baseline library.
This branch is separate from both the baseline and the concurrent decoder.
The useful `walkOrbit_periodic_eq` is stronger than an image-only repetition
rule. It covers partial laps for any map with a positive return p ≤ n.
Still show that the reported p really returns to the mark. The name
`cycleCover_gap_witness` denotes the arithmetic proposition
`2 * 4 = 8 ∧ 2 < 4`. It does not construct a cover.

The line 313 description of `unrleScalar` suggests a scalar decoder. Outside
the clean domain it discards the repeated quartet and the count, emitting
nothing. The theorem `unrle_clean_eq` on clean lists remains correct. These
two kernel checks at the first possible complete run distinguish it from
the settlement model and both shipped decoders (fixture count-0).

From the repository root after run.sh, on Linux with GNU cp

```sh
git fetch --no-tags origin 7271eb73d0847b17bae19adabd93345d6aa18ff1
(
set -eu
cd research/lean-bwt
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/LeanBwt/Counterexample"
cp -as "$PWD/.lake/build/lib/lean/LeanBwt/." "$dir/LeanBwt/"
export LEAN_PATH="$dir:$(lake env printenv LEAN_PATH)"
for f in SmallDec Witnesses; do
  base="$dir/LeanBwt/Counterexample/$f"
  git show "7271eb73:research/lean-bwt/LeanBwt/Counterexample/$f.lean" >"$base.lean"
  lean -R "$dir" -o "$base.olean" "$base.lean"
done
cat >"$dir/probe.lean" <<'LEAN'
import LeanBwt.Counterexample.Witnesses
import LeanBwt.Observability.ChaseSpelling
open LeanBwt.Counterexample LeanBwt.Observability
example : unrleScalar 1 [65,65,65,65,0] = some [] := by decide +kernel
example : unrleList [65,65,65,65,0] = some [65,65,65,65] := by decide +kernel
#print axioms LeanBwt.Counterexample.walkOrbit_periodic_eq
#print axioms LeanBwt.Counterexample.unrle_clean_eq
LEAN
lean "$dir/probe.lean"
)
```
