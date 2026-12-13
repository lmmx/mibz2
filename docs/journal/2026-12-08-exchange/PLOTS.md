# Plots from the research exchange

| Question | Plot | Recipe |
| --- | --- | --- |
| Is the claim backlog growing, overall or by work type? | [Daily flows](claim-flow-analysis/claim-flows.png) · [grouped](claim-flow-analysis/claim-flows-by-type.png) · [six types](claim-flow-analysis/claim-flows-detailed.png) | [Method and code](claim-flow-analysis/README.md) |
| What was added or closed since a checkpoint? | [Burndown balance sheet](claim-flow-analysis/burndown-2026-12-11.png) · [counts and pins](claim-flow-analysis/burndown-2026-12-11.csv) | [Prompt and commands](claim-flow-analysis/burndown-PROMPT.md) · [code](claim-flow-analysis/plot_burndown.py) |
| How do hand-relayed chatbots, two agents and three agents compare? | [Matched hours and overnight trace](relay-turn-analysis/figures/03-relay-pace-all-three.png) | [Plot code](relay-turn-analysis/code/plot_three_setups.py) · [pinned turns](relay-turn-analysis/data/three-setups.json) |
| How did rate, length and continuation change? | [Stepped frequency](relay-turn-analysis/figures/01-turn-frequency-original.png) · [Integrated analysis](relay-turn-analysis/figures/02-integrated-original.png) | [Metrics and code](relay-turn-analysis/README.md) |
| How does a sync barrier differ from continuous exchange? | [Timing diagrams](relay-timing-modes/README.md) | [Plot code](relay-timing-modes/plot-relay-timing.py) · illustrative, not observed timings |
| How can C glide without holding up A and B? | [Hybrid timing diagram](relay-timing-modes/sync-barrier-with-glider.png) | [Protocol note](2026-12-11-glider.md) · [plot code](relay-timing-modes/plot_glider.py) |

Run the three-setup renderer with Python and Matplotlib, keeping the data next
to the code directory. For fresh comparisons, use equal UTC windows; count
published research turns once each and exclude setup and administrative commits.
Publication rate is not reasoning time, quota use or evidence quality.
