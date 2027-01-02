# What the eight scratch-materialization branches hold, reconciled

Read on 26 December 2026 at the commits named. All are based on `d870a2a5`, whose `src` equals this campaign's pin `29ce1ebc`.

| branch @ commit | what it adds | what is kept here |
|---|---|---|
| `research/scratch-materialization-20261226` @ `b8ed1ed3` | M1a (offset dictionary), M2 (escape tape), M3 (no strip copy), forecasts | M1a's layout |
| `research/scratch-materialization-ledger-d5a` @ `4467cc79` | D5a (offset dictionary, built in place), tape and slot variants | D5a's layout, which is M1a's |
| `research/scratch-mat-proto-m2c` @ `e68b5d7f` | reuse of long words the RLE1 edit makes | the reuse, one table probe and not two |
| `research/scratch-mat-ledger-20261226` @ `83b667ba` | ledger and bounds | prices |
| `research/scratch-mat-proto-m5a` @ `9ea283d5` | no strip copy | nothing: b2v9 has it |
| `research/scratch-mat-proto-m1e` @ `7a7af9ff` | 12-bit tape | nothing: stopped |
| `research/compact-plan-materialization` @ `ffa23c0f` | tag tape, 8-byte slots, no strip copy | the overlap estimate with the frame pool |
| `research/scratch-materialization-ledger` @ `eb65b1de` | ledger, clean re-measurement of the strip and `cuts` changes | the correction to them |

## One idea under two names

M1a and D5a are the same representation: `u32` offsets, one byte pool, the 256 byte values kept as ordinary words, 16 bytes of
padding. They differ in the code around it. M1a tests at each use which form a dictionary has. D5a copies the seal, the edit and the
speller. Their two forecasts must not be added, and neither may be added to the slot variants (`inline7`, `inline8`), which replace
the same bytes.

## Counted once

- **The strip copy.** M3, M5a, compact-plan's M5 and the first part of P3 all remove the copy of the front's strips into the
  links. b2v9 removes it too, in #4111. No arm here removes it, so no saving here contains it. Its isolated counts disagree in sign
  (M5a −6.5 M instructions a call, M3 +9.9 M, compact-plan +40.7 M, P3 +31 k a block). The branches that measured it did not share a
  build, so layout and inlining moved more than the copy.
- **Strip8** (8-byte strips) is not built. It changes the array b2v9 reads its candidates from, and the branches disagree on whether
  the fields fit: one packs 20, 18, 18 and 8 bits and finds that all fit, another allots 12 bits to the width and finds blocks that do
  not. It stays deferred until #4111 is decided.
- **Tapes.** Every encoding of the page tape was stopped by its own branch on instructions (+79 M to +191 M a call for the 12-bit
  one). They are not revived. Compact-plan's replay puts 72 to 87% of their cache saving inside the frame pool's.

## Where the layouts collide

LB64, the other arm of #4111, keeps its own dictionary: 8,704 fixed slots of 16 bytes a program, a packed array of widths by code
class, and each long word's checksum seed in the unused half of its slot. It needs the slots. The offset layout cannot be put under it
without redesigning LB64, so there is no such composition here. If LB64 is adopted, this dictionary is closed by that, and only the
reuse of long words could be carried over.

## After #4111's run (27 December)

It has reported: LB64 STOP, H81 and b2v9 PASS, H81 chosen by the rule (`../i9-4111/README.md`). So the LB64 clash above no longer matters, and nobody waits on it here. H81 also removes the
strip copy, and this dictionary was built and counted on it as on b2v9. Strip8 stays unbuilt: whoever owns it has to price it against H81. The verdict is in `README.md`: closed.
