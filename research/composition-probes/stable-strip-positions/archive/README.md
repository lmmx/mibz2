# Evidence preserved at the stop

This directory holds the original working records for the investigation.
The readable summaries, forecasts and decision rules are one level up.
These are research inputs and results. No decoder reads the archives.

From the repository root, restore only the files you need. Use a fresh
directory for this archive, separate from any new builds or results.
The largest expanded set is about 871 MB of assembly.

```sh
P=research/composition-probes/stable-strip-positions
A="$PWD/$P/archive"
R=$(mktemp -d)
(cd "$A" && sha256sum -c SHA256SUMS)
for k in records supplement traces callgrind sources; do
    tar --zstd -xf "$A/$k.tar.zst" -C "$R"
done
cat "$A"/assembly.tar.zst.?? | zstd -dc | tar -xf - -C "$R"
```

| Archive | Contents |
|---|---|
| records | Original visit tables, path logs, per-case responses (error text or output length and digest), build, property, library, acceptance and simulation logs, reports, disassembly excerpts and registration validation. Duplicate names across arms denote independent exports. |
| supplement | P14 mask, P25 excerpts, RLE census and an early W1 worker report. |
| traces | Original stock strip records, P11 training boundary and P26b positions. Extract just `stock.trace` for P75. The census writer appends, so never point it at this copy. |
| callgrind | All 163 raw `.cg` files, including controls and stopped arms. Use the recorded splits and matching listings. No hardware timings. |
| assembly | All 88 original `.asm` files in one compressed tar split into three numbered pieces. Concatenate in numeric order. |
| sources | The 19 ordinary whole-export patches against stock, plus W1 on #4027. Each contains only the changes under `src/`, with ordinary Git prefixes. Also six historical helper scripts. The maintained transforms and harnesses are outside the archive. |
| ci-4097.json | Earlier exact-head CI report with the two exceptions. It is a snapshot and grants no approval. |

For example, `tar --zstd -xOf "$A/sources.tar.zst" patches/h81.patch`
prints the cumulative source change at the tested Rust base. It is
already included when using `build.py`. The one-off helpers in
`helpers/` include source and plan writers. They are historical
material only. Do not run them to rebuild or change the PR.

## Failed and incomplete records

- The initial E7 and H10 compile attempts accessed private members
  (`e7-check.log`, `h10-typecheck.out`). The first B4 test harness
  referenced a removed type (`b4-prop-*-first-harness.log`). Later
  exports superseded these failed setup attempts.
- Stock and W1 had an unmasked `the_policy_here` failure under a
  five-CPU affinity and four-CPU quota. The stock reproduction and
  four-CPU check are in [W1](../W1.md). Some negative properties
  deliberately panic, including stale ids and a decreasing cursor.
  Use the final test result in the log.
- The original S10 comparison failed on reused storage. Preserve that
  failure separately from the matched-length S10h diagnostic. See
  [S10](../S10.md) and [replay](../replay.md). No result was promoted
  from the diagnostic.
- P75 stopped at the forecast. There is no P75 execution log, candidate
  or result. The workstation attempt also has no result.
- Raw inputs, decoded buffers and the stock mutation byte oracle are
  regenerated per [replay](../replay.md). Generated executables,
  dependency trees, transient working directories, credentials and
  live coordination state are excluded. No extra trial was run to fill
  missing logs at handoff.
