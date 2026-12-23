# Core projector: validation records (claim `core-projector`)

The tool is in [research/projectors](../../projectors/README.md) (`core`, `combine`, `tools/`); the
write-up is `docs/journal/2026-12-19-core-projector.md`.

| directory | what | in or out of sample |
|---|---|---|
| `retro/` | elimination-chain screen (A, B, V1, V3, V6): `retro.sh`, outputs, the Callgrind profile, Cachegrind memory side | in sample (developed against it) |
| `oos/` | hot-loop sweep, Huffman and MTF front: `predict.sh`, `PREDICTIONS.txt` frozen in 9b10511 before any timing, `SCORE.md` | out of sample |
| `calibration/` | bench-stage-counters-i9 1t default, per stage cycles, IPC and mispredicts | post hoc |
| `combine/` | Open's walk, block 85: core cycles joined with the latency projector's stalls | post hoc |
| `audit-47b4dd2d91.md` | `tools/hot_loop_audit.py` on master 47b4dd2d91 | regression table |

Profiles (Callgrind `--branch-sim=yes`, through `tools/branch_profile.py`) are committed beside the
runs that used them, except the walk's and v0.5.33's, which are reproducible from the steps in
`combine/walk-block85.sh` and `calibration/README.md`.
