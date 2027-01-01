# Prospective freeze

Inputs are data/shapes.json and data/train.jsonl.gz only. Timestamp,
binary hashes, CPU model and quota are in its first row. The collection
order, timing arms, formulae, seven pairs per input/worker cell and
thresholds are fixed by PLAN.md, collect.py and score.py. No c03/c07
target wall times or service traces have been collected. SHA-256 of
forecast.json is 8ca39a4a4baab65a854e4ac2b23fc783d1203f67decc9348ec80e3bf6f2f19bd.

Each forecast is the median over 151 draws (seed 4242). Use the nearest
measured W outside [2,4], sample W=2 or 4 equally at W=3. Draw an entire
control trace per training input, retain its internal co-variation and
transfer a randomly selected one of the five closest measured block triples
(log bit length and log decoded size, unit penalty for mixing first W and
steady positions). Preserve destination sizes and order. The experiment
uses the release's own scan plus an untimed block oracle for these features,
so this is a prediction given input structure, not a free online predictor.
Use two measured feeder costs, constructor time and last-read to drop.
Transfer each role's median achieved/requested dose by arm. Record actual
doses for audit only. No tuning from perturbation wall times.

Calibrate each predictor once by the median over four training cells of
(median untraced zero-dose / median predicted trace control). This prices
unmodeled costs crudely. The unchanged baseline borrows the same overlap
control forecast across arms. The ranges are empirical central 95% of
service draws, conditional on the fit. Direction uses ratios of forecast
medians against median paired wall ratios. Use 2,000 resamples of rounds
within cells (shared indices across arms) for observational uncertainty.
Noisy observations stay in the denominator. Resolved subset requires both
interval endpoints in one direction class. Spread uses the same metrics,
including T10 in absolute errors, T2–9 vs T10 for ratios. Known history
scores and all fitted scalars are committed alongside the numerical freeze.
