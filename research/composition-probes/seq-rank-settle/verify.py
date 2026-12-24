"""Recompute every price and score without rebuilding or repeating a timed call."""

import csv
from pathlib import Path
from statistics import median
import subprocess
import sys

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"


def screen_order():
    """Include round zero and compare the executed arm order with probe.rs."""
    seen = {}
    with (RESULTS / "screen.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            key = r["corpus"], r["layout"], r["api"]
            i = int(r["round"])
            arms = "03" if key[0] == "distinct" else "0123"
            n = len(arms)
            index = seen.setdefault(key, 0)
            j = index % n
            assert i == index // n
            assert r["arm"] == arms[(i + (j if i // n % 2 == 0 else n - 1 - j)) % n]
            seen[key] += 1


def resources():
    """Reproduce the expansion cost and the final process memory and steal totals."""

    def rows(name):
        with (RESULTS / (name + ".tsv")).open() as f:
            return list(csv.DictReader(f, delimiter="\t"))

    before, owned, lazy = (rows(k) for k in ("expansion", "owned", "lazy"))
    for layout in ("default", "jcc"):
        x = [r for r in before if r["layout"] == layout]
        assert [int(r["round"]) for r in x] == list(range(5))
        print(
            layout,
            "swapped peak KiB, faults",
            *[median(int(r[k]) for r in x) for k in ("peak_kib", "minflt")],
        )
        for arm in ("0", "3"):
            one = [
                r for r in owned if (r["layout"], r["corpus"], r["arm"]) == (layout, "onebyte", arm)
            ]
            print(
                layout,
                "onebyte arm",
                arm,
                "peak KiB, faults",
                *[median(int(r[k]) for r in one) for k in ("peak_kib", "faults")],
            )
    print(
        "lazy process steal ticks",
        *[sum(int(r["steal_ticks"]) for r in lazy if r["arm"] == arm) for arm in ("0", "3")],
    )


def coverage():
    """Check the screen's route predictions against the actual winner and both controls."""

    def counts(stem):
        with (RESULTS / (stem + ".txt")).open() as f:
            rows = list(csv.DictReader(f, delimiter=" "))
        result = {}
        for row in rows:
            key = row.pop("corpus")
            assert key not in result
            values = {k: int(v) for k, v in row.items()}
            assert values["blocks"] == values["fallback"] + values["settled"]
            assert values["queued"] == values["late_refusal"] + values["settled"]
            assert values["settled"] <= values["admitted"] <= values["queued"]
            assert values["queued"] <= values["bitmap"] <= values["blocks"]
            result[key] = values
        return result

    screen = counts("audit")
    primary = {name: screen[name] for name in ("wikidata", "distinct")}
    lazy = counts("lazy-coverage")
    assert lazy == {**primary, **counts("audit-scale16")}
    assert counts("plain-coverage") == counts("direct-coverage") == primary
    for name, row in lazy.items():
        assert 0 <= row["bytes"] <= sizes[name]
        print(name, "settled", row["settled"], "of", row["blocks"], "late", row["late_refusal"])


def replay(scorer, data, summary):
    """Reject partial results, inconsistent output lengths and stale summaries."""
    raw = RESULTS / f"{data}.tsv"
    with raw.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            n = int(r["bytes"])
            name = r["input"] if data == "small" else r["corpus"]
            assert n == sizes.setdefault(name, n) and n > 0
            assert int(r["ns"]) > 0 and int(r["peak_kib"]) > 0
    artifact = RESULTS / f"{summary}.tsv"
    got = subprocess.check_output([sys.executable, HERE / f"{scorer}.py", raw])
    if got != artifact.read_bytes():
        raise ValueError(f"drift in {artifact}")
    with artifact.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def compatibility():
    """Check the changed external producer without rescoring the earlier screen."""

    def records(stem):
        with (RESULTS / f"small-{stem}.txt").open() as f:
            return list(csv.DictReader(f, delimiter=" "))

    rows = records("coverage")
    audit = {(r["variant"], r["corpus"]): r for r in rows}
    assert len(rows) == len(audit) == 6
    for a in "PU":
        for name in ("b2", "wikidata", "text"):
            r = audit[a, name]
            assert int(r["output_bytes"]) == sizes[name]
            assert int(r["settled"]) + int(r["exhausted"]) <= int(r["queued"])
            assert 0 <= int(r["queued"]) <= int(r["bitmap"]) <= int(r["blocks"])
            assert all(r[k] == audit["P", name][k] for k in ("blocks", "bitmap", "queued"))
    assert sizes["b2"] == sizes["wikidata"]
    p, u = (audit[a, "wikidata"] for a in "PU")
    extra = int(u["resized_bytes"]) - int(p["resized_bytes"])
    assert extra == int(u["queued"]) * 512 * 1024
    print("x1 additional initialized bytes", extra)
    stages = records("stages")
    assert [r["variant"] for r in stages] == ["P", "U"]
    for row in stages:
        a = row["variant"]
        assert sum(int(v) for k, v in row.items() if k not in ("variant", "queued")) == int(
            row["queued"]
        )
        assert all(row[k] == audit[a, "b2"][k] for k in ("queued", "exhausted", "settled"))

    # The timing binaries for B and P must be exactly the original ones.
    def digests(stem):
        lines = (RESULTS / f"{stem}.txt").read_text().splitlines()
        return [line for line in lines if line.startswith(("base ", "lazy "))]

    original = digests("machine")
    assert len(original) == 4 and original == digests("small-machine")
    checks = (RESULTS / "small-checks.txt").read_text()
    assert (
        checks.count("exact B P U") == 6
        and checks.count("1024 edits and source fault matched B P U") == 4
    )

    scores = replay("small", "small", "small-summary")
    with (RESULTS / "small.tsv").open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert len(rows) == 864 and {r["peak_kib"] for r in rows} == {"35904"}
    print(
        "Compatibility RSS censored. Steal ticks B P U",
        *[sum(int(r["steal_ticks"]) for r in rows if r["arm"] == a) for a in "BPU"],
    )
    for a in "PU":
        r = audit[a, "b2"]
        vs = [x for x in scores if x["ratio"] == a + "/B"]
        assert len(vs) == 6
        loss = any(x["input"] == "b2" and float(x["lo"]) > 1 for x in vs)
        exhausted = 2 * int(r["exhausted"]) > int(r["queued"])
        print(a, "b2 direct exhaustion over half", exhausted, "resolved loss", loss)
        if a == "U":
            time_ok = not exhausted and all(
                (float(x["lo"]) <= 1 if x["input"] == "text" else float(x["hi"]) < 1) for x in vs
            )
            print("U clears timing conditions for further consideration", time_ok)
    # Separate diagnostics. No substitution for the recorded time or memory samples.
    peak = subprocess.check_output(
        [sys.executable, "-B", HERE / "small_rss.py", RESULTS / "small-peak.tsv"]
    )
    assert peak == (RESULTS / "small-peak.txt").read_bytes()
    exe = (RESULTS / "small-peak-exes.txt").read_text().splitlines()
    assert [row.split(" ", 1)[1] for row in exe] == [
        r
        for r in (RESULTS / "small-machine.txt").read_text().splitlines()
        if r.startswith(("base ", "lazy ", "upstream "))
    ]
    with (RESULTS / "rebuilt.txt").open() as f:
        builds = list(csv.DictReader(f, delimiter=" "))
    assert [" ".join(r[k] for k in ("layout", "variant", "original")) for r in builds] == exe
    assert all(
        len(bytes.fromhex(r[k])) == 32
        for r in builds
        for k in ("original", "rebuilt", "text", "stripped")
    )
    print("Peak-only U/B ratios", *[r.split()[-1] for r in peak.decode().splitlines()])
    price = subprocess.check_output([sys.executable, "-B", HERE / "clearing.py"])
    assert price == (RESULTS / "small-clearing.txt").read_bytes()
    print("Reproduced the 45 GB/s sensitivity check")
    delivered = (RESULTS / "delivery.txt").read_text().splitlines()
    assert len(delivered) == 6
    targets = {"runs", "onebyte", "pattern", "records", "random", "distinct"}
    for line in delivered:
        name, length, sha, outcome = line.split(" ", 3)
        targets.remove(name)
        assert outcome == "exact U both layouts" and int(length) == sizes[name]
        assert len(bytes.fromhex(sha)) == 32
    assert not targets
    assert (RESULTS / "bufcheck.txt").read_text().count("8 sticky CRC checks matched B P U") == 2
    assert "fill_buf exposed 99000 bytes" in (RESULTS / "bufnegative.txt").read_text()
    print("U delivery lengths and sticky CRC checks present in both layouts")
    tests = (RESULTS / "upstream-tests.txt").read_text()
    assert "337 passed; 0 failed; 7 ignored" in tests and "test read::rank_storage ... ok" in tests
    miri = (RESULTS / "upstream-miri.txt").read_text().split("miri 0.1.0", 1)[1]
    assert "test read::miri_reader_reuse ... ok" in miri
    assert miri.count("test runs::ranks::tests::miri_front_ranks_") == 2
    assert miri.count("test result: ok.") == 2 and "2 passed; 0 failed" in miri
    print("U test transcripts present, including reader reuse under Miri")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("run verification with Python assertions enabled")
    sizes = {}
    print("Historical scatter cap ns per thin run", round(122.29 / (4 * 14.39), 3))
    moved = 96.2 - 69.0
    print("Proposal front increment in cycles per nominal thin run", round(moved / 14.39, 3))
    print("Two-worker constructor scale check M cycles", round(70.8 - 0.5 - moved, 1))
    screen_order()
    screen = replay("score", "screen", "screen-summary")
    rss = replay("score", "rss", "rss-summary")
    bounds = replay("reprice", "screen", "bounds")
    for b in bounds:
        matches = [
            s
            for s in screen
            if (s["layout"], s["api"], s["corpus"], s["ratio"])
            == (b["layout"], b["api"], b["input"], b["test"])
        ]
        assert len(matches) == 1 and matches[0]["margin_vs_B_ms"] == b["headroom_ms"]
    print(f"Reproduced {len(screen)} time ratios, {len(rss)} peak ratios and {len(bounds)} bounds")
    for variant in ("owned", "lazy"):
        cells = replay("owned", variant, variant + "-summary")
        missed = [f"{r['corpus']}/{r['layout']}" for r in cells if r["pass"] != "True"]
        print(variant, "missed" if missed else "screen passed", *missed)
    resources()
    matched = replay("owned", "matched", "matched-summary")
    coverage()
    for row in matched:
        print("settlement", row["corpus"], row["layout"], row["verdict"])
    sizes["b2"] = sizes["wikidata"]
    compatibility()
