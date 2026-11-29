# Keep the scanner's syms across a stream's end: paired native run

Registration (frozen before data): `docs/journal/2026-11-29-allocator-syms-end-peek-registration.md`.
Base master `5bd8e3b9`; candidate `47f2a2de` (prototype `d6d53a37` cherry-picked). VM: Intel Xeon @ 2.10GHz, 4 vCPU, rustc 1.99.1, `bzcat` example (shipped `StreamDecoder`), n = 15 paired ABBA rounds per cell, 1 warm-up each. Corpora from `mkcorp.py` (text source: tracked `*.md/*.rs/*.py/*.toml` at `5bd8e3b9`). Raw JSON sha256 `d3271da3d993911132c21cbe8c5a1e2ce095fbb0a8348c73e389747b29f0e532` (not committed; reproducible with `harness.py`). Exactness: every output byte-identical to `bzip2 -dc`, both builds, both allocators.

Allocator (a) default glibc, (b) `MALLOC_MMAP_THRESHOLD_=131072`. CPU = child user+sys. Interval: paired log ratios, Student t (df 14).

See `table.md` for every cell. Verdict under the frozen rule: clause 1 (gain) PASS, five of six (b) multi-stream cells wholly below 1 at 95% (−6.2% to −16.9% CPU; minor faults −41% to −74%); clause 2 (no (a) loss at 99%) PASS; clause 3 (RSS) PASS, median ratio 1.000 everywhere; clause 4: `cargo test` all suites pass, clippy `-D warnings` and fmt clean. Clause 5 (CI paired Benchmark) is read on the PR.

Caveat: `s_random` t=1 reads +3.9% (a) and +4.9% (b) with wide intervals ([0.944, 1.143], [0.945, 1.164]); single-stream inputs execute only the added 48-bit probe once per block (about ten per 8 MiB), so a real per-block cost of that size is implausible; CI's paired bench (`random` is a secondary corpus there) is the check.
