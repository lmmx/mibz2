# Physical T116 lane-width trial

At sixteen anchors, does changing the shipped four-lane Open walk to forced-unroll eight, then sixteen, reduce the time to decode whole blocks on the i9-10900K? Which hardware counter scopes can explain a change? The primary endpoint is unprofiled wall time for the complete decode_block loop, including construction, walk, stitch, RLE1 and CRC. A separate process wall includes parsing, startup and teardown. This is a mechanism trial. It changes no production default.

## Registration

| Item | Frozen value |
| --- | --- |
| Investigation | decoder-composition--t116-i9-stage3-recipe |
| Recipe | bench-t116-i9-stage3 on research/t116-i9-stage3-recipe |
| Library and inputs | 5e7ef854e5ee867ba528fe1b2de62c2e80cdb54b and a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a |
| Stage 2 receipt | 835e2a1e95ae44bf57f4985b070a4ce179675c51, #3010. Walk Ir per pass 843205123, 878636552 and 875811812. |
| Scope procedure | #3018, retained reader and uncertainty bounds |
| Work | 12 hashed Wikidata windows, 431 complete blocks per pass, 233 replay blocks. Four repetitions of the decode loop in every measured driver. |
| Regime | GenuineIntel 06-A5 i9-10900K, logical CPU 2 pinned, frequency/governor, SMT siblings and turbo state recorded. |
| Budget | One attempt, 90 minutes including builds and scoring. Each phase reserves at most 28 minutes for PMU work. Single perf capture or analysis commands have a 180-second cap. No same-pin retry. |
| Pairing | 12 training pairs at 4/8, seed 116048. After the forecast commit, 12 new pairs at 8/16, seed 116816. Randomized measurement type in each round and arm order within each adjacent pair. |
| Output | One result bundle with every pair, observation order, frequency, counter groups, flat and inclusive estimates, unresolved ancestry, losses/qualification errors, both forecasts and wall verdicts. |

The recipe uses the ordinary atomic runner. The phase boundary must commit a forecast from complete training inputs before admitting the holdout. The cooperative decoder grid currently takes fixed arms and measures each in every round. It has no PMU callback or forecast-commit transition. The queue reservation and exact ready signal are separate from this branch registration. The initial queue claim is t116-i9-stage3-queue.

## Exact work and blind boundary

[screen.json](screen.json) preserves the source, input, compiler and arm identities from the stage-2 manifest. [build.py](build.py) checks all twelve content hashes, the full rustc and Cargo identity and the hashed lane, driver and verification sources. It constructs isolated default-feature, locked release builds. Four receives no patch. Eight and sixteen receive only their screened macro patches. Each parity executable compares the bytes and CRC to Plain block by block. The four-pass observed fold must be f352bf7c8f541e6b over 838800784 output bytes. The receipt keeps each local ELF hash and build ID; every sampled ELF has its recorded build ID checked. Paths and local linker versions can change the ELF hash across machines.

Training runs only widths four and eight. The locked files comprise the registration commit, raw training rows, per-scope CSVs, both predictions or their exact unavailability, and input digests. A fresh private Git repository commits these, writes a self-contained forecast.bundle, verifies it, fsyncs the bundle and commit marker, and reads the forecast back by commit ID. Only then can the recipe build or run sixteen, including its parity executable. A stop before the commit cannot expose sixteen. The final bundle includes the complete standalone forecast commit. The holdout has fresh eights and never refits the training eights. Failure of an attributable build ratio exits at F0. A failed or unqualified PMU observation is published as such. The remaining unprofiled controls can still establish a wall result.

## PMU acquisition and interpretation

The box must list the SKL aliases with their registered event, umask and cmask. The receipt keeps both detailed and verbose perf listings. Group A has pending, pending cycles, L2-miss stall cycles and issued uops. Group B has blocked fill-buffer requests, L3-miss stall cycles, retired L2-missing loads and retired L3-hit loads. Each group includes instructions and cycles. Strong pinned user groups must schedule all members at 100%. Both sets of fixed counts are retained. The total-scope reducer uses group A for the fixed events. One 4-lane group calibration sets a constant period per event for the trial. There is no tuning against sixteen.

For each scheduled event, perf records exactly one driver with DWARF call chains. The parser checks the selected counter type/config, constant-period pinned user filter, sample-record reconciliation, zero LOST, LOST_SAMPLES, THROTTLE or UNTHROTTLE records, event name, CPU, PID and driver build ID. It audits all walk specialisations in each binary for external tail jumps as in #3018. For the first training four-lane instruction recording the workstation also retains a raw perf.data next to the attempt directory, identified by SHA-256 in the summary. The other scratch recordings are reduced one at a time. The evidence bundle holds the per-event weights and sample counts. A physical capture exceeding 3 GiB, a failed recording or a first subthreshold walk count stops further acquisition of that event. Missing cells remain missing. A budget limit can leave the counter grids incomplete.

Flat means sample IP in a walk root or the three named helpers. Inclusive means a root appears in the user ancestry. Every recording separately retains positively identified walk, resolved outside and unresolved weights; the latter is never silently assigned. At least 100,000 positively identified walk samples per recording are required for a walk model. The two F0 ratios are tested against the pinned inclusive instruction ratios within ±0.5%. For the inclusive F0, aggregate matched W and U to obtain [W_high/(W_low+U_low), (W_high+U_high)/W_low]. For flat, record its ratio, sample support and F0 as a diagnostic. A passing flat ratio does not qualify it as an inclusive measurement.

For interpreting the inclusive model, unresolved weight exceeding 0.5% of witnessed walk in a recording or a median sampled/unprofiled driver wall outside [0.95, 1.05] for a required arm/event withholds the endpoint using it. The instruction-only F0 stop uses its own quality checks. Missing retired-L2-miss data withholds the separate K4 price. Zero positively identified walk samples leave the completed wall pairs available. These are prospective physical-qualification rules. They bound attribution uncertainty and screen for gross observer effects. They do not bound skid or eliminate sampling variance. A counter qualification failure cannot substitute a flat or whole-process count for a missing walk event. FB_FULL / PENDING_CYCLES is blocked requests per nonempty cycle.

## Frozen scoring

For each width comparison report the median of twelve within-pair whole-block wall ratios and its exact two-sided sign interval (third through tenth sorted values). Upper bound below one gives FASTER, lower bound above one SLOWER, otherwise UNRESOLVED. Report the process wall the same way. Retain round order, individual values and the fresh-eight/training-eight wall ratio for drift. Interval interpretation requires independent matched pairs. Complete separation of the first six and last six paired ratios flags drift and withholds the automated wall verdict. For independent exchangeable continuous ratios this particular ordering has probability 2/924. Other evidence of dependence at readback also withholds the interval verdict.

The process and qualified walk secants use the unchanged pinned predict.py on actual four-pass counts. Keep absolute predictions and ratio predictions separately. Held-out tolerance is 0.05 of S8 and 0.01 of C8, with the original sign, interval and comparison-to-one rules. The flat secant is a diagnostic. The conditional predictor uses the separately qualified inclusive measurements divided by four, with actual issued uops. Its F1, fixed-ROB lambda interval, break-even overlap, curve and F2 are those of predict16.py. F1 failure makes sixteen a timing control. Report measured C, S and C−S along with a claimed cycle effect; the conditional stall forecast alone cannot establish a win. Price the exposed K4 L2 miss only from aligned qualified inclusive ratios (S/L2_miss) × I/(C−S). The recipe’s speed decision is always based on unprofiled wall.

## Verification

From the repository root:

```sh
python3 -m unittest discover -s research/composition-probes/t116-i9-stage3-recipe
python3 -m unittest discover -s research/composition-probes/t116-i9-counter-qualification
python3 frontier/tools/frontier.py check
```

After evidence returns, inspect forecast-commit.txt against the bundled Git ref, the training SHA-256 and the raw phase records. A timeout, unsupported event, failed parity or partial grid is a scoped receipt. Only the ordinary reviewed, green, exact-pin queue and runner may perform the physical trial.
