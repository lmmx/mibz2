# How much of the copy-free crossing survives real MTF/RLE2?

Part of investigation `decoder-composition--oracle-crossing-composition`. Registered 7 December
2026, **before any timing**. Diagnostic oracle screen: no production path, adoption or release
gate changes.

## Question

The no-copy run (`../nocopy/`, bundle `oracle-crossing-nocopy/run-20261207T011001Z.tar.gz`)
crossed 83.88 ms with scanning, construction and MTF/RLE2 ideal, segment codes and order
supplied, and the unread edge scratch copy skipped (`SCMa0`, 64.74 ms, 12 of 12 rounds), leaving
about 19 ms of headroom. That headroom belongs to the whole pipeline's move from oracle to real,
not to any one producer. This run puts one real stage back, MTF/RLE2, and keeps everything else
as in `SCMa0`:

| arm | ideal parts | walk | edge scratch copy |
|---|---|---|---|
| `SC` | S, C | shipped | yes (**control**, the 2x2's and composition run's control) |
| `SCa0` | S, C | codes and order supplied | skipped (**primary**: real MTF/RLE2) |
| `SCMa0` | S, C, M | codes and order supplied | skipped (the 64.74 ms arm, replicated) |

**Primary:** `SCa0` against `SCMa0` prices real MTF/RLE2 in the copy-free setting: how much of the
headroom it spends, and whether `SCa0` still crosses. **Secondary:** `SCa0` against `SC` asks
whether supplied codes and order help with MTF/RLE2 real.

If real MTF/RLE2 alone spends most of the headroom, the paid route needs a change upstream as
well as a wiring-to-emitter handoff; if it does not, the handoff is the better-justified build.

## Prior attempts

The 2x2 measured `SCa` (codes and order, copying) at 96.12 ms against `SC` 107.50 ms; the
composition run re-measured it at 97.05 ms. Neither skipped the copy with MTF/RLE2 real. The
no-copy run supplies the child, switch, counters and rule reused here.

## Implementation

`src/main.rs` is the no-copy child (`../nocopy/src/main.rs` at `c0c818ef`) with the arm table
replaced by these three arms; both copy-free arms set `crossing::set_skip_unread_copy`. `physical.py`
is the no-copy scorer with these arms, control `SC`, seed 20261209 and the rule below. The root
crate is unchanged from `c0c818ef`.

VM smoke at the registering head (2 vCPU, smoke corpus, Rust 1.97 offline, no `perf`; not evidence of
time): three rounds, every arm libbzip2-identical, both copy-free arms supplying every four-lane
block and copying 0 B, `SC` copying 893,224 B, no fallback.

## Frozen contract

As the no-copy run's: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`,
clean checkout at the ready pin; Wikidata x4 (838,800,784 B out) against libbzip2; each child
one fresh process, `BzReader::parallel(data, 10)` unpinned (8 lazy workers), record pass, timed
decode into a sink, hashed check pass; memory-controller bytes around the timed decode with
per-child idle correction. 12 complete paired rounds, arm order from
`random.Random(20261209 + round)`, per-child timeout 180 s. One attempt; measurement cap 1,800 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the no-copy run: incomplete or duplicated grid, failed child, output differing from
libbzip2, plan differing, supplied information missing, a replay falling back, construction not
ideal, a copy-free arm copying any scratch bytes or `SC` not copying a positive count, or a median
package temperature more than 5 °C from `SC`'s (or one unreadable outside smoke). Missing or
multiplexed memory-controller readings leave bytes unmeasured, not void.

- **REAL-MTF-STILL-CROSSES** if `SCa0`'s median is at most 83.88 ms, at least 8 of 12 rounds are
  at most 83.88 ms, and its paired 95% interval against `SC` lies below 1;
- **REAL-MTF-SPENDS-THE-HEADROOM** if it does not cross and its median exceeds `SCMa0`'s by at
  least the headroom `83.88 ms - median(SCMa0)`;
- **REAL-MTF-NOT-CROSSED** otherwise.

Reported beside the class: `SCa0/SCMa0` paired wall ratio, the milliseconds spent and their share
of the headroom, and the `SCa0 - SCMa0` byte difference. `SCa0/SC`: **CODES-HELP** if wholly below
1, **CODES-HURT** if wholly above, otherwise **CODES-UNRESOLVED**, with the byte difference.

## Running it

Workstation: `just submit bench-oracle-crossing-mreal` at the ready pin. Local smoke:
`python3 research/composition-probes/oracle-crossing-composition/mreal/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/mreal/test_physical.py`.
