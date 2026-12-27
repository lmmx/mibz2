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

At 10:16 the exact query below returned no research refs. The frontend
hold 3795cea16ade3ab8d62c89b9365fe3e44a3d29dd was live. I assigned no
theorem credit to unpublished work.

```sh
git ls-remote --heads origin 'refs/heads/research/lean-bzip2-*'
```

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
