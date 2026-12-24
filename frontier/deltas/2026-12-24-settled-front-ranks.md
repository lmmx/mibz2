claim: decoder-composition--settled-front-ranks
by: claude-code
outcome: partial
evidence: research/composition-probes/settled-front-ranks/README.md, results/vm.txt, results/i9-stations.txt; source #3940 at c92ce3b1; i9 rows from recalibrate-0535/run-20261222T041351Z

**What was asked:** whether #3940's front, which writes Open's first pass itself, can delete that work on the routes it does not cover, and what that is worth in wall time there.
**What I found:** the pooled in-memory reader, the stream decoder and the calling-thread decoder all still write run records and read them back. On a 4-CPU VM, removing both takes the pooled reader to 0.918 [0.885, 0.952] of its time on held-out blocks and 0.905 [0.881, 0.928] in an aligned build; `decode` to 0.906 and 0.929. Instructions fall by the same 7 to 8%.
**Streaming:** the VM's 0.93 does not carry to the i9's default. There the serial scanner needs about 133 ms of a 154 ms wall and each of six workers about 118 ms. Slowing the VM's scanner until it binds takes the gain from 0.914 to 1.000 [0.986, 1.014]. Expect a gain at four workers or fewer, nothing at six or more.
**What changed:** a research record, a patch on #3940's commit (off by default, no new `unsafe`) and an exploratory i9 recipe. No decoder source.
**What's next:** `bench-settled-front-ranks-i9` says whether the pooled gain survives. Adoption waits for #3940, a cheaper refusal on `text`, and the production lane.
**Caveats:** nothing here is measured on the i9. #3940's own gain roughly halved between a VM and the i9. `text` executes 2.1% more instructions on one thread.
**Incidents:** none
**Utility:** 2 | names which routes a worker-side saving can reach, and prices the pooled one.
