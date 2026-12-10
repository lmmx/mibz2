# Pricing Seat B's encoded-length rank fold against Open's avoidable assembly

[fold.cpp](fold.cpp) builds the residual tables with the unchanged Open edge/word oracle (`open_walk_skip/lane_reuse.cpp`) and runs Seat B's single-use rank fold ([22:23](../../../../docs/journal/2026-12-08-exchange/2026-12-10-2223-seat-b-rank-fold.md)) as one assertion-free `noinline` function. Its inputs are the ones Open would hold: the successor, a dictionary code per row and dictionary word lengths. Every ruler's next ruler and encoded segment length is checked against a direct walk on all 233 blocks ([checks.csv](checks.csv)). [results.txt](results.txt) has the instruction counts and the assembly comparison. `fold_baseline` is the shared row loop alone (ruler test, successor and length loads, record store); the fold minus it is the floor of a fold fused into an existing row pass such as wiring.

Reproduce (from this directory):

```sh
d=../../../../docs/journal/2026-12-08-routing-and-spelling
g++ -O2 -g -std=c++17 -I$d/open_walk_skip -I$d/bwt_surface_and_output_cuts/grammar fold.cpp -o fold
./fold WINDOWS/w*.bin > checks.csv
for k in 16 64; do FOLD_K=$k valgrind --tool=callgrind --toggle-collect='fold_encoded*' ./fold WINDOWS/w*.bin > /dev/null; done
```
