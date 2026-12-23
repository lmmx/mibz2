"""PERFORMANCE-POLICY §2 rule 2, workload-weighted (owner decision, 14 December 2026; #3336).

One pure function so that the §3.5 release judge, the §5c recalibration scorer, adoption
scoring and the trade-off sensor read the same delegated envelope. Inputs are paired wall
cells (candidate/base): corpus, threads, point, lo, hi (95% interval). Outputs a status and
plain-language lines:

- ``none``: no primary wall loss beyond noise.
- ``delegated``: only `text` loses beyond noise, inside the envelope; accepted by rule, reported.
- ``owner``: a primary loss outside the envelope; Louis's decision (the integrating author may
  still refuse or defer it without asking).

The envelope (every condition):
1. No Wikidata wall loss beyond noise at any cell. Wikidata has precedence; its losses are
   never delegated.
2. Every `text` cell's loss is at most TEXT_MAX (point estimate) at every thread count.
3. A substantial Wikidata gain: some Wikidata cell faster beyond noise with point at most
   WIKIDATA_SUBSTANTIAL (at least 5% faster). It need not be at the losing thread count.
4. Proportion: that Wikidata cell's conservative gain (1 - hi) is at least RATIO times the
   largest `text` loss (point - 1).

Absolute latency (milliseconds), CPU (§2d) and memory (rule 4) are reported and weighed as §2
says; they are not inputs here. Correctness, memory safety and bounded resources are §1.
"""

TEXT_SMALL_MAX = 1.015
TEXT_MAX = 1.05
WIKIDATA_SUBSTANTIAL = 0.95
RATIO = 3.0


def assess(cells):
    """(status, lines) for wall cells [{corpus, threads, point, lo, hi}, ...]; pure."""
    wiki = [c for c in cells if c["corpus"] == "wikidata"]
    text = [c for c in cells if c["corpus"] == "text"]
    lost = lambda c: c["lo"] > 1.0  # noqa: E731
    wiki_loss = [c for c in wiki if lost(c)]
    text_loss = [c for c in text if lost(c)]
    if not wiki_loss and not text_loss:
        return "none", []
    label = lambda c: (
        f"{c['corpus']} {c['threads']}T {c['point']:.4f} "  # noqa: E731
        f"[{c['lo']:.4f}, {c['hi']:.4f}]"
    )
    if wiki_loss:
        return "owner", [
            "Wikidata wall loss beyond noise (never delegated; Wikidata has "
            "precedence): " + "; ".join(map(label, wiki_loss))
        ]
    worst = max(c["point"] for c in text) - 1.0
    head = "text wall loss beyond noise: " + "; ".join(map(label, text_loss))
    any_gains = [c for c in wiki if c["hi"] < 1.0]
    if max(c["point"] for c in text) <= TEXT_SMALL_MAX and any_gains:
        best_any = max(any_gains, key=lambda c: 1.0 - c["hi"])
        return "delegated", [
            head,
            f"inside the delegated envelope (§2 rule 2, 2026-12-20 small-loss clause): "
            f"worst text loss {worst:.1%} <= {TEXT_SMALL_MAX - 1:.1%} with Wikidata gain "
            f"{label(best_any)} and no Wikidata loss beyond noise",
        ]
    gains = [c for c in any_gains if c["point"] <= WIKIDATA_SUBSTANTIAL]
    best = max(gains, key=lambda c: 1.0 - c["hi"], default=None)
    why = []
    if max(c["point"] for c in text) > TEXT_MAX:
        why.append(f"a text cell is more than {TEXT_MAX - 1:.0%} slower")
    if best is None:
        why.append("no Wikidata cell at least 5% faster beyond noise")
    elif 1.0 - best["hi"] < RATIO * worst:
        why.append(
            f"Wikidata's conservative gain {1.0 - best['hi']:.1%} ({label(best)}) is under "
            f"{RATIO:g}x the worst text loss {worst:.1%}"
        )
    if why:
        return "owner", [head, "outside the delegated envelope (§2 rule 2): " + "; ".join(why)]
    return "delegated", [
        head,
        f"inside the delegated envelope (§2 rule 2): Wikidata "
        f"{label(best)}, conservative gain {1.0 - best['hi']:.1%} >= "
        f"{RATIO:g}x the worst text loss {worst:.1%}; text loss at most "
        f"{TEXT_MAX - 1:.0%}",
    ]
