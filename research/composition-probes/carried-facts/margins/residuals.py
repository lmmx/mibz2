"""Break-even arithmetic for these two specific representations, after observing both."""

import argparse
import csv
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from anchor import measured, SIBLING, REGISTRATION  # noqa: E402
from price import BASE, C, MODE, PATH, Screen  # noqa: E402


def width(s, sample, terms):
    """Charge full x1 work against the actual within-pair W1 wall estimate."""
    cost = terms["charged_ns"]
    tickets = C["clips"]
    assert tickets == terms["opportunities"]
    ctrl = sample["control"]["wall_ms"]
    start = s.anchor = ctrl * sample["wall_ratio"]
    gate = ctrl * (0.99 if s.build == "default" else 1.0)
    budget_ms = start - gate
    residual = start - ctrl + terms["saving_ms"]
    assert residual > 0
    issue = cost["three-way issue"]
    prep = issue + cost["epoch and packing"]
    read = cost["read 16-byte ticket"]
    exits = cost["variable exits"]
    flat = s.q["ticket"] * tickets
    variants = {}

    def test(key, seal=0, wire=0, pay=0):
        # The original stages are large enough to cover the deletions.
        # Only their *changes* are applied to the observed anchor.
        wall = s.evaluate({"elim_seal": seal, "wiring": wire}, {"issue": pay})
        variants[key] = dict(
            freed_ns=seal + wire,
            charged_ns=pay,
            paired_ms=wall,
            paired_ratio=wall / ctrl,
            ms_to_gate=wall - gate,
            zero_residual_ms=wall - residual,
            fraction_of_residual_needed=max(0.0, (wall - gate) / residual),
        )
        return wall

    test("free_three_way_issue", issue)
    test("free_producer_and_read", prep, read)
    test("free_large_loop_exits", wire=exits)
    joint = test("delete_both", prep, read + exits)
    test("delete_both_except_sequential_issue", prep, read + exits, flat)
    # In the already measured single-store primitive the ticket body
    # is a four-u32 write. Grant no expense for reordered destinations,
    # splitting, checks, or retrieval.
    test(
        "sequential_issue_per_rounded_group",
        prep,
        read + exits,
        C["rounded_stores"] * s.q["ticket"],
    )
    factor = s.evaluate({}, {"one core ms x1": 1e6}) - s.anchor
    assert abs(factor - 0.416) < 1e-8
    return dict(
        control_ms=ctrl,
        start_ms=start,
        gate_ms=gate,
        required_ms=budget_ms,
        core_ms_x1=budget_ms / factor,
        required_ns_per_clip=budget_ms * 1e6 / (factor * tickets),
        paper_residual_ms=residual,
        sequential_issue_ns=s.q["ticket"],
        producer_and_read_ns=(prep + read) / tickets,
        residual_budget_ns_per_clip=(gate - joint) * 1e6 / (factor * tickets),
        deletions=variants,
    )


def interior(s, terms):
    """Use only the vectors reached in the real R1 comparison loop."""
    s.anchor = measured()[s.build]
    with (HERE / "coverage.tsv").open() as f:
        obs = list(csv.DictReader(f, delimiter="\t"))
    assert len(obs) == 431 and sum(int(x["calls"]) > 0 for x in obs) == 233
    active = [v for v in obs if int(v["calls"]) > 0]
    assert all(0 < int(v["skips"]) < int(v["issued"]) for v in active)
    checked = sum(int(x["reached"]) for x in obs)
    groups = sum(int(x["skips"]) for x in obs)
    issued = sum(int(x["issued"]) for x in obs)
    visits = sum(int(x["visits"]) for x in obs)
    assert visits == C["tickets"] and groups <= issued <= C["interior64"]
    value = s.op("settle_l1_byte") - s.op("crc_unfused_byte")
    scan = terms["charged_ns"]["seal scan"]
    assert abs(C["dictionary_bytes"] * value - scan) < 1e-6
    gross = groups * 64 * value
    removal = {"spell_settle": gross}
    free = s.evaluate(removal, {})
    paid = s.evaluate(removal, {"scan": scan})
    ticket = s.evaluate(removal, {"issue": visits * s.q["ticket"]})
    target = (0.99 if s.build == "default" else 1.0) * s.anchor
    factor = s.evaluate({}, {"one core ms x1": 1e6}) - s.anchor
    return dict(
        control_ms=s.anchor,
        issued=issued,
        body_calls=checked,
        reached_grants=groups,
        visits=visits,
        avoided_bytes=groups * 64,
        differential_ns_per_byte=value,
        saved_core_ms_x1=gross * 1e-6,
        seal_ms_x1=scan * 1e-6,
        target_ms=target,
        free_markers_ms=paid,
        free_markers_ratio=paid / s.anchor,
        free_everything_ms=free,
        credit_after_scan_ns_per_visit=(target - paid) * 1e6 / (factor * visits),
        credit_without_scan_ns_per_visit=(target - free) * 1e6 / (factor * visits),
        one_ticket_ns=s.q["ticket"],
        only_sequential_ticket_ms=ticket,
    )


def scale(s, ledger):
    """Compare the scale of the measured shortfall with the 29 separate offers."""
    s.anchor = ledger["split_ms"]
    with (HERE.parent / "extension/results/ranking.tsv").open() as f:
        ranking = list(csv.DictReader(f, delimiter="\t"))
    rows = ledger["rows"]
    assert len(rows) == len(ranking) == 29 and {r["id"] for r in ranking} == set(rows)
    # Recompute the signed deltas independently. Do not claim that these
    # opportunities are disjoint or usable in a different representation.
    gains = {}
    for name, row in rows.items():
        delta = s.anchor - s.evaluate(row["removed_ns"], row["charged_ns"])
        assert abs(delta - row["saving_ms"]) < 1e-8
        gains[name] = max(0.0, delta)
    subsets = {
        "all": list(rows),
        "focus": [r["id"] for r in ranking if r["focus"]],
        "no_match": [r["id"] for r in ranking if r["history"] == "New"],
    }
    assert [len(x) for x in subsets.values()] == [29, 24, 17]

    def summary(ids):
        return dict(
            positive=[k for k in ids if gains[k] > 0],
            sum_individual_gains_ms=sum(gains[k] for k in ids),
        )

    target = 838800784 / 1e7
    factor = s.evaluate({}, {"one core ms x1": 1e6}) - s.anchor
    other = json.loads(SIBLING.read_bytes())
    assert other["verdict"] == "KEEP" and other["registration"] == REGISTRATION
    a1 = other["builds"][s.build]["candidate"]["wall_ms"]
    need = (a1 - target) / factor
    leading = max(rows, key=lambda k: rows[k]["ceiling_ms"])
    return dict(
        target_ms=target,
        stack_to_target_ms=ledger["stack_ms"] - target,
        split_to_target_ms=s.anchor - target,
        retained_ms=a1,
        retained_to_target_ms=a1 - target,
        retained_to_target_core_ms_x1=need,
        equivalent_ns_per_retained_row=need * 1e6 / C["m"],
        max_ceiling_id=leading,
        max_ceiling_ms=rows[leading]["ceiling_ms"],
        individual={k: summary(xs) for k, xs in subsets.items()},
    )


def report():
    """Return the two layouts without mixing their prices, panels or anchors."""
    actual = json.loads((PATH / "W1-i9.json").read_bytes())
    assert actual["verdict"] == "STOP"
    expanded = json.loads((HERE.parent / "extension/results/ledger.json").read_bytes())
    out = {}
    for b in BASE:
        s = Screen(b)
        assert expanded[b]["mode"] == MODE
        rows = expanded[b]["rows"]
        trial = actual["builds"][b]
        out[b] = {
            "W1": width(s, trial, rows["W1"]),
            "R1": interior(s, rows["R1"]),
            "scale": scale(s, expanded[b]),
        }
    return out


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--check", action="store_true")
    args = cli.parse_args()
    text = json.dumps(report(), indent=2) + "\n"
    file = HERE / "residuals.json"
    if args.check:
        assert file.read_text() == text
    else:
        file.write_text(text)
    print(text, end="")
