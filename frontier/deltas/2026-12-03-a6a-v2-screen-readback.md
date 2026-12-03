claim: a6a-v2-screen-queue
by: codex
outcome: done
evidence: evidence commit 7882b5918254a76d078a2149e4059aea738c87d2; a6a-v2-screen/run-20261203T100542Z.tar.gz; SHA-256 2d38859ae7e1385981e1217621ff9e4ec32625793f9accd3dffa0c2f2bb01ffc

# A6a physical screen: frozen verdict VOID

The one registered physical attempt completed on the i9-10900K, from
10:05:38Z to 10:11:29Z on 3 December 2026. It returned **VOID**, reproduced
exactly by the scorer from the frozen recipe commit. This is not evidence of
physical transfer or a production acceptance, and the historical CPU-target
STOP remains unchanged. No repeat is queued or justified by this result alone.

## Immutable evidence and completeness

The 24,200-byte bundle's SHA-256 was verified against its published receipt
before reading its measurements. `commit.txt` and `commits.txt` match:

- Recipe: `df5608c24a6eae300f07c24b71a89df0f0918086` (#2417).
- Candidate: `6908d990ae94ec0648a7902d3aacd31633771e2e`.
- Matched base: `59065a5b73c5406e8c035a0e6b5136df929b39c8`.
- Independent exact-head review: #2419, integrated at `751d69dac9`.

`registration.json` records eight pairs, all 20 registered cells, settle 0.5,
and `smoke=false`. Both builds report Rust 1.99.1. The archived binary hashes
are candidate `6c4479fad3ad5c15770a0c4bcc2426d4de78eb26b15fd1df45710e6166e6c500`
and base `67cd63c19f4ec235c263a0c84337616a691ae5903eb2dc159cf2ef8149a7056c`.
The host has ten physical cores, twenty logical CPUs and the complete affinity
mask; quota discovery records the full effective cgroup-v2 hierarchy as unlimited.
The governor is powersave and EPP is balance_performance; no settings were changed.

All **40 untimed full-output SHA-256 checks** match their independent libbzip2
references, including exact decoded lengths. All **320 timed rows** are present,
with no decoder errors and matching output lengths/hashes. Wikidata x4 has
compressed SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`
and 838,800,784 output bytes. Text is explicitly pinned to v0.5.22 / `88178376434f`,
with 15,875,364 output bytes and compressed SHA-256
`dfdb0c7c4c1fc17ec6f317c4be87aba1cfbc9aa3fc25a6ef81779f56e13b034c`.
The remaining five input hashes and full parity records are retained in the bundle.

## Why the frozen rule rejects it

Every timed row has `throttled_ms = null`: **320 of 320 rows** lack the finite
zero required by the prospective registration. The archived machine facts also
say `throttling=false`, meaning this probe could not read the counter; it is
not a per-row measurement of zero throttling. The harness's `throttled()` reader
returns unavailable when it cannot obtain the effective cgroup's throttling
fields. The archive does not contain those raw cpu.stat files, so the precise
missing-field versus read-failure cause is not established here.

`others_busy` never exceeds 1.03 (frozen maximum 1.5), and all `steal_pct` values
are zero. Those observations and the unlimited quota fact cannot substitute
retroactively for the required timed throttling measurements. No row was removed,
no null was converted to zero, and no threshold or validity rule was changed.
The scorer emits exactly 320 `invalid or contaminated timed throttled_ms: None`
problems, `parity_ok=true`, `valid=false`, `pass=false`, and `verdict=VOID`.
Re-running `bench/a6a_v2_screen.py judge` at the frozen recipe pin reproduces the
entire archived `verdict.json` object exactly.

## Descriptive measurements only

These are all archived paired candidate/base contrasts. Their 95% intervals and
CPU/RSS ratios are preserved for diagnosis, **ineligible for a transfer or
adoption conclusion** because the validity gate failed first. Wall ratios below
one describe shorter elapsed time in this invalid attempt; they do not repair it.

| Corpus | Threads | Wall ratio [95% CI] | CPU ratio | Peak RSS ratio |
|---|---:|---:|---:|---:|
| text | 1 | 1.01230 [0.41616, 2.46235] | 1.00119 | 1.00893 |
| text | 4 | 0.96760 [0.90746, 1.03171] | 0.97975 | 0.98025 |
| text | 8 | 0.98890 [0.90625, 1.07908] | 0.99529 | 0.97944 |
| text | 10 | 0.97390 [0.86692, 1.09407] | 0.99506 | 1.01071 |
| text | 12 | 1.02295 [0.97099, 1.07769] | 1.00788 | 1.00177 |
| wikidata | 1 | 0.99743 [0.99085, 1.00405] | 0.99605 | 1.00000 |
| wikidata | 4 | 0.98195 [0.96642, 0.99772] | 0.97947 | 1.01018 |
| wikidata | 8 | 0.92432 [0.90485, 0.94420] | 0.92914 | 1.00280 |
| wikidata | 10 | 0.94358 [0.73298, 1.21469] | 0.93185 | 0.99466 |
| wikidata | 12 | 0.91843 [0.78644, 1.07257] | 0.93513 | 0.97616 |
| onebyte | 1 | 0.98790 [0.96107, 1.01548] | 0.98611 | 0.99465 |
| onebyte | 8 | 1.09993 [0.80598, 1.50109] | 1.00813 | 1.00000 |
| pattern | 1 | 1.00756 [0.93895, 1.08119] | 0.98625 | 1.01316 |
| pattern | 8 | 1.03162 [0.91633, 1.16143] | 0.99464 | 0.98931 |
| random | 1 | 1.00088 [0.98820, 1.01373] | 0.99947 | 1.00000 |
| random | 8 | 0.98487 [0.93969, 1.03223] | 0.99916 | 1.00113 |
| records | 1 | 0.99652 [0.97412, 1.01943] | 0.99625 | 1.00000 |
| records | 8 | 1.02928 [0.97278, 1.08906] | 1.00817 | 1.00120 |
| runs | 1 | 0.93201 [0.78472, 1.10695] | 1.00000 | 1.00000 |
| runs | 8 | 0.97805 [0.79356, 1.20542] | 1.00000 | 1.00395 |

The scorer also retains its secondary onebyte/8T condition (9.99% point wall loss
without the required compensating primary gain). That is diagnostic output,
not a GUARD-HOLD verdict: VOID has precedence. No primary regression flag or
memory flag was emitted, which is likewise not acceptance of invalid data.

## Disposition and next action

The bounded physical attempt and its readback are complete. Mark both its
original run card and the queue publication card done, and remove only its queue
row under ordinary ownership. Preserve the immutable bundle and reviewed branch.
The ready tag is an evidenced, non-runnable hygiene reference after row retirement;
this workflow has no guarded compare-and-swap retirement signal, so it is not
blindly cleared or moved.

Physical transfer remains unestablished. Before any separately registered future
screen, resolve the existing collector's unavailable-counter behavior and define
its relationship to unlimited quota prospectively; verify the raw required machine
facts on the target before spending a measured attempt, with independent scrutiny
of the actual recipe. The frozen result here stays VOID. This contribution performs
no new infrastructure work, no automatic rerun and no production adoption.

Implementation PR #2417 remains preserved and unmerged: ordinary take-review
refused its released producer base `e3e80e46325f05fa8dde51500664c81578632fe9`,
which is not an ancestor of the frozen implementation. The source-path reservation
and #2405 production-admission dependency are separate; neither is bypassed by
physical execution or by closing these bounded run obligations.

Utility: 3 — completes actual physical execution and preserves a reproducible
validity failure before a performance or adoption claim could be made.
