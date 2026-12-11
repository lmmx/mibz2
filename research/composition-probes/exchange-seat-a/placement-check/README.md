# Independent check of the primary-only two-pass placement

Seat B's kernels ([wired-rulers](../../exchange-seat-b/wired-rulers/wire.cpp)) recounted with Callgrind instead of a basic-block counter, built with a different compiler (GCC 13.3, not 14.2), plus a cache simulation at the i9-10900K's private L2 geometry (256 KiB, 4-way). Shipped Open's wiring and walk are run through the same simulator. Numbers: [results.txt](results.txt).

Reproduce: `python3 docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/reread/prepare.py SCRATCH`, then `g++ -O3 -march=x86-64-v3 -std=c++17 -g -ISCRATCH -I.../bwt_surface_and_output_cuts/grammar wire.cpp`, then `valgrind --tool=callgrind --cache-sim=yes --D1=32768,8,64 --LL=262144,4,64 ./wire WINDOWS/w*.bin` and `callgrind_annotate --inclusive=yes`. For Open, run the unchanged `tie_driver 1 WINDOWS/w??.bin` with the same options (see ../open-stages).
