# T, carry scanning workers into the first decode epoch

[Rule](T-RULE.md) at `8ceac7513`. [Implementation](team/README.md)
and decoder source at `11509491d`. The [failed fixture](results-T/first-fault.txt)
and its correction at `091c37b71` precede the first valid trial cell.

## Default layout, 05:08 UTC

[Complete trace summary](results-T/default.txt) from
`team/probe.py "$S" mechanism --layouts default`. The checker consumes
the original control's records after return and compares all 1,724
plans and finishes on each ×4 call. It compares every byte on all ten
files. One early read of the unfinished 20-request log stopped at the
then end of file. After the worker exited, the same file contained the
full 6,900 lines and passed. No call was repeated.

| Input | Request | Active | Epochs | Background starts, control → T | First epoch workers also scanning, control → T |
|---|---:|---:|---:|---:|---:|
| ×4, forced | 1 | 1 | 1 | 0 → 0 | 1 → 1 |
| ×4, forced | 8 | 8 | 1 | 14 → 7 | 1 → 8 |
| ×4, eligible | 10 | 10 | 1 | 18 → 9 | 1 → 10 |
| ×4, eligible | 20 | 10 | 1 | 18 → 9 | 1 → 10 |
| Separate dump | 10 | 10 | 1 | 18 → 9 | 1 → 10 |
| Windows, forced growth | 4 | 4 | 2 | 9 → 6 | 1 → 4 |
| Text | 10 | 8 | 2 | 23 → 16 | 1 → 8 |
| One-byte runs | 10 | 2 | 2 | 11 → 10 | 1 → 2 |

At ten both main cells recorded ten channels including the common
completion queue, nine reports, nine assignment deliveries and no
surplus. The two-worker case recorded one delivery and eight surplus
retirements. Failure checks joined all 18 cases, including growth
refusal. Both dense inputs refused before decode. The additional
single-denial case succeeded with three reservation attempts, three
epochs, 27 starts, 431 plans and 209,700,196 verified bytes.

Charge 140.9 µs including the additional small vector. The priced
690 µs start saving leaves 549.1 µs gross of discount, 408.2 µs
under double charges, meeting the 300 µs screen. At nine starts that
stress case needs at least 31.31 µs a start to break even and 64.64 µs
to clear the screen. No timing proxy was substituted for a start.
There is no evidence here about migration or cache-line state.

All nine [machine-code signatures](results-T/assembly-default.txt)
matched. The uninstrumented 34 calls, 2,026 public error triples and
58 successful mutation payloads matched the original. The native policy
test reported the same five cores against four CPUs as the control.
The consistent-mask library checks and the second layout are pending.
No workstation decision yet.

## 05:54 UTC, aligned trial

The default T library suite also passed on the consistent mask (342
passed, seven ignored), with the separate ×4 witness. The unrestricted
topology assertion is the same as in the [S controls](S-CHECKS.md).
The [JCC32 trial](results-T/jcc32-trial.txt) passed the eighteen
failure cases, both dense refusals and all its per-block checks. It
also returned the same 34 valid outputs, 2,026 error triples and
58 successful mutation payloads in the separate public build.
All nine [JCC32 signatures](results-T/assembly-jcc32.txt) matched.
Await the aligned control and complete aligned library check before
deciding T. No dispatcher timing has been taken.

## 06:22 UTC, aligned control

The [complete aligned summary](results-T/jcc32.txt) matches the
default record byte for byte after replacing the layout name. This
includes starts, active and reused workers, per-block accounting on all
ten inputs, surplus retirements and growth. For both ×4 and the long
distinct input the plan and finish checks consumed all records
and the public worker count stayed at ten. Starts fell by nine and the
paper adverse net remained 0.4082 ms. The aligned library checks must finish before the local verdict.

## Local decision, 06:34 UTC

**Pass the registered local screen.** Keep T as a separate hypothesis
behind the sparse-wiring comparison. No measured wall gain and no
second experiment queued. The [complete public results](results-T/public.txt)
have 68 matching valid calls. Per layout the 2,026 errors and the 58
successful mutation outputs agree with control. Each consistent-mask
suite passed 342 tests with seven normally ignored. The explicit ×4
witness passed separately. The JCC32 native topology probe reproduced
the same five-cores-of-four report as the control.

All nine duplicated starts disappear on both long files, both layouts.
The channels, reports, receiver closures and additional short vector
are charged. There is no new block-path synchronization, copy of a
dictionary or second set of decoder scratch. The double-cost price
remains above the rule's 0.30 ms. The [frozen point](T-RULE.md) stands
at 125.308 ms. A worker's borrowed jobs finish before the scope exits.
As with the control, [thread cleanup can continue](EXIT.md).

The [cold contrasts](LIFETIME.md) on an older i9 implementation add
a downside. Its first ×4 call also launched nine workers and it
reduced the uncovered amount by about 0.54–0.62 ms. Additional CPU
more than consumed it on the point estimates. That implementation
keeps threads after return and adds per-decoder locks. Neither the
measured change in work there nor the current count of nine starts
establishes this implementation's elapsed cost. Do not combine the
T and S prices or submit T in place of the registered comparison.
