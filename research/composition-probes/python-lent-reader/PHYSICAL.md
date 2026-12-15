# Python delivery on the i9

Frozen 15 December 2026, before timing either route. This is a comparative
development screen under PERFORMANCE-POLICY §2c. The question is whether
bringing the public in-memory reader to Python pays at its native dispatch
knee once the caller actually receives immutable Python bytes.

Both routes meet the architectural condition (ii) in README.md. They use the
existing automatic pool, which the VM cannot select, with no intermediate
whole-output allocation. Known size also pays a serial first touch. Measure it
directly to test whether that cost masks a win from the pool. Eligibility for
dispatch still requires exactness, the verified source pins and review below.

## Registration

* `bench/cooperative/bench-python-lent-i9.json`, registration
  `5692f67b8b174fed433d4d70a88f3c26a84f9b5a8e0084275bf119b0d1eae56d`.
  The candidate code is `49ca892e1518848eedfecf8e2c7154c3321180c6` over
  production `a17830b731fa80436a289085ddf49e9849e1b2a2`. Run
  `python3 research/composition-probes/python-lent-reader/score.py check` at the
  proposed pin. It checks production and candidate source identity.
* The unrestricted i9-10900K, all 20 logical CPUs, unpinned. Use the registered
  SHA-256 inputs Wikidata (209,700,196 decoded bytes) and text (7,937,675).
  Sample one thread, four, ten at pool dispatch, and twenty at host capacity.
  In each of two batches settle for up to 60 seconds, record the settle
  result and host regime, and use ab's 100 ms prespin and sysfs readings.
  Each batch has a discarded warmup round, then six paired rounds rotating
  six arms through all positions. The second cycle reverses order. Total
  576 timed child processes. Estimate seven minutes including builds, with
  600 seconds per batch and 1,200 cumulative active seconds, one attempt.
  Release work has priority at dispatch and at the batch boundary.
* The first Python warmup builds both CPython abi3-py310 extensions from this
  checkout with identical release settings. It caches them under
  `target/python-lent/<pin>`. The child checks the pin, toolchain, interpreter,
  wrapper and binary digests before timing. No installation or input staging
  on the workstation. Python startup, importing and verifying the modules
  are excluded. Each child reads the compressed file, decodes once and
  hashes every output byte with the same streaming hash as ab.
* Compare `py-blocks` against shipped `py-file` at `last_byte_s - read_s`,
  including reader construction, iteration, owning each chunk, consuming
  it through the streaming hash, EOF and checking verification. Compare
  `py-exact` against shipped `py-decompress` at `api_s`, including all allocation,
  first touch and assembly, through return with the result live. Only the
  candidate in this second pair receives the correct decoded size. A gain
  would support a separate caller-supplied size path. It would say nothing
  about discovering output size cheaply.
* Report both pairs' full wall time too, including reading the file and
  hashing the result. Record aggregate CPU and peak RSS. The corresponding
  Rust `mibz2-inmem-lent` and `mibz2-whole` arms quantify remaining distance to
  a Rust consumer. Their output ownership differs and ab samples native
  worker threads. They have no vote on which Python path advances.

## Validity and action

Before dispatch require the README exactness checks, exact-head independent
recipe review, green required checks, a separate verified queue-row grant,
the queue entry and verified ready signal. Check receipts and ready history
first. No queue edit is authorised by an ordinary research lease.

Verify the returned archive against its evidence receipt. On the extracted
final directory run `python3 research/composition-probes/python-lent-reader/score.py
BUNDLE_DIR DISPATCHED_SHA`. Require the exact plan, full grid and stable
regime, batch digests, no overrun, all successful terminations, valid spans
and the registered output hashes. A partial, invalid or mixed grid cannot
advance either route. The cooperative archive retains samples and batch
regime, while the child checks output length and build digests locally.

For each route independently, pair within global round and report geometric
mean candidate/control time with a two-sided 95% Student t interval on the
12 log ratios. Report median latency, derived decimal GB/s, CPU ratios and
median MiB as diagnostics. The preselected cell is Wikidata at ten threads.
If any cell on either input has a lower bound above one at either boundary,
repair or defer. Otherwise advance a route to its own production evaluation
only when its preselected API or EOF upper bound is below one. Other results
are inconclusive. The intervals are per comparison. There is no family-wide
claim, pooled score, production adoption decision or extra run in this budget.
