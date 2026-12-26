claim: decoder-composition--cheap-strip-constructor
by: antigravity
outcome: partial
evidence: candidate 38ed6ebdd5de7e6bd748f49ae7ce9b2ac546c26f on base 935239c7f9eabd1a01b87fd8a29988d78bde0fb6; recipe bench/cooperative/bench-cheap-strip-constructor-i9.json (digest 84ba5df834eaeeb3, unqueued)

# b2v9 beats H81 and stock across D/J, held-out and distinct; P75 closed on cost

- **H81 excess breakdown (archived `callgrind-3.24.0`, 117 training blocks):** H81's outlined builder costs +48.1% (D) / +45.3% (J) more than stock from `#[inline(always)]` register-spill explosion (`F` spills 1.13M -> 9.13M in worker), `consume!` merge branch mispredicts (293.1k Bcm = 4.10M U), and 4-word `image` scatter + `gather` (+1.55M U).
- **P75 slot ownership:** Supply proved 117/117 training + 52,011/52,015 synthetic (`p75.py`), but **closed on cost** (gross budget <= 10.508M U before indirect `owner[v]` lookups, mate updates, and extra writes in already-spilling L/F; does not remove `consume!`).
- **Two builders compared apples-to-apples (same-machine `callgrind-3.22.0` vs locally rebuilt `stock` and `h81`):**
  - `b1` (`split-h81`, outlined H81 unchanged) loses to local `h81` on all 6 `(layout, split)` pairs (+0.91M to +1.60M U, +0.16% to +0.26%).
  - `b2v9` (3-pass `Split-F-Merge`, zero-branch `x < rank`, fixed `[u32; 65536]` / `[[u32; 4]; 16384]` safe views, full-overlap `G ∩ I` removing +20.0% more bytes) beats local `h81` on all 6 pairs: held total `0.995578` (-1.921M U, D) / `0.995560` (-1.957M U, J); held worker `0.994415` (-0.559%, D) / `0.994313` (-0.569%, J); distinct `h06` total `0.997624` (-1.869M U, D) / `0.997749` (-1.797M U, J); `dBcm` -228k to -304k (-712k to -936k vs stock).
  - Ablations `b2v10a` (dropping fixed views added +16.44M Ir bounds checks, `DLmw` unchanged) and `b2v10b` (3-word `i_out` saved 25k `D1mr` at +18.8k `D1mw` / +15.5k `DLmw`) closed cleanly.
- **Validation (`b2v9`, D and J):** exact `wiki` (209,700,196 B), `x4` (838,800,784 B, 10T), `h06` (122,400,000 B, 10T); 1,606/1,606 fault mutations exact vs stock oracle (`responses_sha256: 381b277e...`, `detail_sha256: acbafc86...`); 342/342 lib tests (7 ignored) and 932 `x4` Programs accepted in both D and J; census 368/369 direct blocks with `ns >= 16` and `most <= 16383` (`max_nodes/most` 0.851 wiki / 0.874 h06, 0 spirals); zero new `unsafe`.
- **Risk / caveat:** No i9 wall time measured yet. Vs `h81`, `b2v9` trades +3.61M to +7.08M Ir (`issue_only` 1.003-1.005), +224k to +344k D1, and +40k to +94k DL for -228k to -304k Bcm (`double_misses` 0.989-0.995).

**Next:** Independent exact-head review of the PR and draft i9 registration `bench/cooperative/bench-cheap-strip-constructor-i9.json` (unqueued, unsignalled). After owner/review approval, run the cooperative i9 comparison (`stock`, `h81`, `b2v9`, `*32`) on Wikidata x4 at 10T; advance `b2v9` over H81 only if median paired `b2v9/h81 < 1.000` and `b2v932/h8132 < 1.000`. PR #4097 left unchanged.

incidents: none
