# The newer reader leaves the S path off

The public decoder now has another way into `construct_ranks`.
It makes the same queues but has no RLE metadata to pass on.
On archived master `1e842bc17d6d`, the unmodified S patch maintained
the exact direct recovery counts and never selected sparse recovery
through that caller. The source, tests, manifest and lock at
`a60552acc` still agree with that published parent. No changes
to the timing comparison or any other investigation.

[Prediction](TRANSFER-RULE.md) at `84c997cdc` ·
[Build and test procedures](transfer/README.md) ·
[Verification](transfer/verified.txt)

## Control and S, each layout

* All 34 valid public calls passed per build, covering the same
  ten inputs as the [first checks](S-CHECKS.md). Each role's 6,166
  block records matched its corresponding file at the original
  parent byte for byte, including the probe and recovery counts.
  Stable records agreed across arms. The direct path used S on
  4,281 blocks including 928 on ×4.
* All 2,084 mutation and recovery responses agreed with the original
  control. The 2,026 errors and all 58 successful payloads matched
  byte for byte.
* The nine reader tests, the ignored ×4 witness and the four CPU
  identity checks all passed. Each of the one- and four-worker
  public readers went through 232 initial constructions and zero
  retries, producing 209,700,196 exact bytes. The separate spent-walk
  test saw two initial constructions and one retry. Both call sites
  asserted that the RLE collector was off. The guard for S therefore
  stayed false even on retry.
* T and D each applied independently in the source checks. Neither
  was combined with S or rebuilt in this later comparison. There
  were no new unsafe operations.

## What actually changed in code generation

See [default](transfer/assembly-default.txt) and
[JCC32](transfer/assembly-jcc32.txt). The second caller matters for
static attribution. On the original parent the disassembler inspected
`try_program_ranks` with its construction logic inline. On the new
parent it verified the branch from there into `construct_ranks` and
inspected that separate body. Both layouts show 292 decoded instructions
in that symbol on the control and 321 on S. The control calls wiring.
S calls wiring and the 191-instruction sparse collector. Across
parents only the named plan body changed among the compared opcode
signatures in each role. Across arms on this parent, the eight
common bodies outside the plan kept their signatures. Identical
mnemonics need not imply identical code positions, operands or wall
cost. The staged comparison met its rule. The [original proposal](i9/RULE.md)
retains its exact source and original forecast.
