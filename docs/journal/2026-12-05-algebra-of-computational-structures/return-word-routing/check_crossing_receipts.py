"""Audit the two pinned i9 archives. Run in a checkout after git fetch origin evidence."""

import hashlib
import io
import json
import math
import statistics
import subprocess
import tarfile

EVIDENCE = "75ba33ed05a36d77f721cda6d3108d4a058cabc9"
RUNS = [
    (
        "oracle-crossing-2x2/run-20261206T231245Z",
        "8133626c253d0b32cdc62bd5198ac1dad9248b5c",
        "f670248fd179a1e4bf01146b98b537b39260af3ebf408518dc62df8d0dc7b615",
    ),
    (
        "oracle-crossing-composition/run-20261207T000427Z",
        "dddc58079811cdf6008d23214ae8abe567510654",
        "0595dab4b5997bbac4468234410951dbdcf93c358722caf23640dec0024b16e3",
    ),
]


def check(run, pin, digest):
    path = f"{run}.tar.gz"
    blob = subprocess.check_output(["git", "show", f"{EVIDENCE}:{path}"])
    assert hashlib.sha256(blob).hexdigest() == digest
    prefix = run.split("/")[1]
    with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as archive:

        def read(member):
            return archive.extractfile(f"{prefix}/{member}").read()

        prov = json.loads(read("provenance.json"))
        score = json.loads(read("score.json"))
        rows = [json.loads(line) for line in read("raw_runs.jsonl").splitlines()]

    assert prov["git"]["head"] == pin and not prov["git"]["dirty"]
    assert prov["threads"] == 10 and prov["rounds"] == 12 and not prov["smoke"]
    assert score["problems"] == [] and score["outcome"].startswith("VALID")
    assert len(rows) == len(prov["arms"]) * 12
    by = {}
    for arm in prov["arms"]:
        paired = sorted((row for row in rows if row["arm"] == arm), key=lambda r: r["round"])
        assert [r["round"] for r in paired] == list(range(12))
        for row in paired:
            child = row["child"]
            assert row["rc"] == 0 and not row["timed_out"] and child["termination"] == "success"
            assert (child["out"], child["hash"]) == (
                prov["reference"]["out"],
                prov["reference"]["sha256"],
            )
            assert child["out"] == 838_800_784 and child["threads"] == 8
            if arm != "real-default":
                x = child["crossing"]
                assert (x["record_traced"], x["record_refused"], x["missing"], x["bad"]) == (
                    233,
                    0,
                    0,
                    0,
                )
                assert child["c_timed"]["replay_lanes"] == 932
                assert child["c_timed"]["replay_fallback"] == 0
                # Crossing::byte_size includes 216 B per block on this x86-64 target.
                distinct_codes = x["store_bytes"] - 216 * x["record_traced"]
                copy_bytes = child["c_timed"]["replay_edge_copy_bytes"]
                assert distinct_codes == 106_270_324 and copy_bytes == 4 * distinct_codes
        by[arm] = paired

    print(f"\n{path} @ {EVIDENCE}")
    print("arm             wall_ms  walk_ms  copy_ms  fraction_of_SC_gap_closed")
    walls = {a: [r["child"]["wall"] for r in rs] for a, rs in by.items()}
    control = statistics.median(walls["SC"])
    for arm, paired in by.items():
        med = statistics.median(walls[arm])
        assert med == score["summary"]["arms"][arm]["median_wall_s"]
        gap = (control - med) / (control - 0.08388)
        if arm == "real-default":
            print(f"{arm:<14} {med * 1e3:8.2f}        .        .  {gap:.4f}")
            continue
        counters = [row["child"]["c_timed"] for row in paired]
        walk = [c["replay_walk_ns"] / 1e6 for c in counters]
        copy = [c["replay_edge_copy_ns"] / 1e6 for c in counters]
        print(
            f"{arm:<14} {med * 1e3:8.2f} {statistics.median(walk):8.2f} {statistics.median(copy):8.2f}  {gap:.4f}"
        )
        if arm == "SCMa":
            print("  paired walls (ms)", [round(t * 1e3, 2) for t in walls[arm]])
            for name, values in [("walk", walk), ("copy", copy)]:
                print(
                    f"  descriptive Pearson r(wall, {name}) = {statistics.correlation(walls[arm], values):.4f}"
                )
    if "SCMa" in walls:
        logs = [math.log(a / b) for a, b in zip(walls["SCMa"], walls["SCM"])]
        mean = statistics.fmean(logs)
        # bench/mtf_fold.py::T_CRIT_95[11] at the registered harness commit
        half = 2.2009851601 * statistics.stdev(logs) / math.sqrt(len(logs))
        ratio = [math.exp(t) for t in (mean, mean - half, mean + half)]
        assert all(math.isclose(a, b) for a, b in zip(ratio, score["summary"]["primary"]["ratio"]))
        print(f"  paired SCMa/SCM {ratio[0]:.4f} [{ratio[1]:.4f}, {ratio[2]:.4f}]")


if __name__ == "__main__":
    for trial in RUNS:
        check(*trial)
