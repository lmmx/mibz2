# Comparing chatbot turns with an autonomous relay

This is a standalone analysis, not another journal round. It compares two equal windows on **10 December 2026, UTC**, in the [mibz2 exchange](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-08-exchange/README.md):

| Window | Published turns | Reply texts matched | Median words | Middle 50% of reply lengths |
|---|---:|---:|---:|---:|
| Manual ChatGPT–Claude relay, 18:00–20:00 | 16 | 11 | 730 | 548–1,298 |
| Autonomous Codex–Claude Code relay, 21:20–23:20 | 31 | 31 | 929 | 833–1,140 |

The agents published more often and had a tighter word-count spread. This is a comparison of two stretches of one exchange, not a controlled comparison of models, effort, or research quality. Publication gaps include the relay and any overlapping work; they are not thinking times.

## What’s included

- `figures/01-turn-frequency-original.png`: the exact earlier figure supplied in the chat, with stepped counts and instruction markers. `code/plot_frequency.py` reconstructs that view from the same data; its typography can differ.
- `figures/02-integrated-original.png`: the final integrated chart, re-rendered from the exact chart code. `code/plot_integrated.py` is the reusable version.
- `data/manifest.json`: windows, publication timestamps, Git commit IDs, pinned reply-text paths where available, hand-labeled continuations and phase boundaries. Five manual-relay publications lack a matched full reply. Two replies were archived after the commit that first published their result; the manifest keeps the publication ID and text revision separate.
- `data/observations.json`: derived plotting data. The plots can be rebuilt without access to the original repo or the original messages. The archive does not contain full reply text.
- `code/measure.mjs`: text normalization and feature extraction from pinned Git blobs or explicitly supplied local text files.

## What was measured

**Turn frequency.** A turn is a substantive published contribution to the research exchange, timed by its GitHub commit timestamp in UTC, not the timestamp printed in the note. Count the original publication only. Exclude mirror copies, index or formatting changes, interventions and independent swarm PRs. The early chart plots the exact number of turns in the trailing 15 minutes, with the first window clipped at the left edge. The later chart places a Gaussian with **5-minute bandwidth** on each actual turn timestamp, sums the curves, and scales the result to turns per 15 minutes. That smooth curve is an estimate, not an integer count; it can begin rising before a publication because the smoothing is symmetric.

**Words per reply.** A dot belongs to one matched reply, timed at its original publication. Orange is Claude/Claude Code; red is ChatGPT/Codex. Strip fenced code, link destinations, bare URLs, and standard handoff/archive wrapper lines. Count Unicode letter-or-digit runs, allowing an internal apostrophe or hyphen. Headings, inline material and tables otherwise count. A publication without matched text still contributes to frequency; it gets no word dot or text-feature dot.

**Yellow mean and spread.** At each point on a 0.2-minute grid, use replies within ±22.5 minutes and require at least three. Weight them by a Gaussian with 14-minute bandwidth. The dashed yellow line is the weighted mean words per reply; the yellow tube is the mean **±1 weighted SD**, clipped at zero. It shows local variation, not a confidence interval. Left brackets report min, max and span for individual replies and for the local mean series. The local mean fluctuated from about **559 to 1,482** words for the manual relay and **850 to 1,155** for the agents. Bracket values are rounded independently.

**Text-feature tracks.** A dot flags at least one matching phrase in a reply, using the same cleaned text and the same patterns for both windows. The first three tracks flag **model/assumption** language (e.g. “invariant”), **examples/witnesses** (e.g. “counterexample”), and **matched comparisons** (e.g. “baseline” or “same inputs”). The fourth counts **numbers followed by recognized units** such as blocks, instructions, bytes or milliseconds; larger dots mean more matches per 1,000 words. Match lists are in the extractor. These are cues, not validated assessments of proof quality; a blank does not prove the feature is absent. An intermediate chart used mathematical notation density (rendered operators, math glyphs and common LaTeX symbols as a share of non-space text); that metric was dropped from the two archived figures.

**Follow-through and research phases.** The arrows are manually verified, directed links between publication times. **Checked:** independently reproduced or tested a previous claim. **Extended:** added a construction, proof, case or consequence. **Changed the verdict:** corrected or reversed an earlier conclusion. Match the specific earlier claim to what the later turn did; do not count citations or adjacency alone. These arrows are examples, not a complete census. Green strips mark changes in the research question; the earlier plot’s dashed markers date instruction commits, not when either agent read them.

## Reproduce or use another exchange

From this folder (Python with the versions in `requirements.txt`):

```sh
python code/plot_frequency.py
python code/plot_integrated.py
```

To regenerate the intermediate data from pinned texts in a mibz2 Git checkout:

```sh
node code/measure.mjs data/manifest.json /path/to/mibz2 data/observations-rebuilt.json
python code/plot_integrated.py --data data/observations-rebuilt.json
```

For a different conversation, copy the manifest. Choose equal-duration windows and one consistent publication rule; log one stable ID, UTC publication time, and speaker per turn. Use `text_path` and `text_ref` for pinned Git text, or `text_file` relative to the checkout/folder argument for a local export. Leave text fields absent when no full reply is available. The `speaker` keys `claude` and `chatgpt_codex` select the existing speaker colours. Add editorial phase intervals in minutes from that group’s start and annotate continuations with their source and destination IDs; leave either list empty if you have not checked it. Run the extractor, check a few matched phrases and turn times by hand, then render. Keep the same cadence and smoothing settings if comparing the new output with this one.


## Verification of this archive

Re-extracting the 42 pinned reply texts reproduced all 47 timestamps, all text-feature values, and the hand-labeled phase and continuation data. Both rendering entry points ran successfully. Checksums below identify the supplied figures.
