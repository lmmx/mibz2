"""One atomic pair of cells, or a clearly marked VM rehearsal."""

import argparse
import json
import os
import time
from pathlib import Path
from tempfile import TemporaryDirectory

import stage
from stage import TARGET, NAMES, plan, build, ideal, runner, study


def collect(out, tmp, physical, single, deadline):
    """Verify, run and recheck each corpus and write the complete process rows."""
    host = ideal.check_host(out, require_i9=physical, require_perf=physical)
    allowed = set(host["cpus_allowed"])
    cores = ideal.parse_lscpu_e((out / "lscpu-e.txt").read_text())
    cores = [sorted(set(c) & allowed) for c in cores if set(c) & allowed]
    if len(cores) < 2:
        raise ValueError("need at least two cores")
    x4 = tmp / "x4"
    x4.mkdir()
    if physical:
        if single is not None:
            raise ValueError("i9 input is fixed")
        full = ideal.materialize_wikidata_x4(x4)
        single = tmp / "one.bz2"
        with full.open("rb") as source:
            single.write_bytes(source.read(study.INPUTS["vm"][0]))
    else:
        full = x4 / "four.bz2"
        full.write_bytes(single.read_bytes() * 4)
    for i, source in enumerate((single, full)):
        data = tmp / NAMES[i]
        data.mkdir()
        mode = ("vm", "i9")[i]
        path = study.corpus(mode, source, data)
        path_raw = data / (study.INPUTS[mode][3] + ".raw")
        p = plan(i, physical, path, cores)
        log = out / NAMES[i]
        print("running", p, flush=True)
        with study.budget(deadline):
            r = runner.run_plan(
                p,
                screen_bin=tmp / "dispatch",
                real_bin=None,
                out_dir=log,
                use_perf=physical,
                timeout=90,
                prewarm_s=0,
                perf_scope="timed",
            )
        ideal.save_json(log / "summary.json", r)
        if r["failed"] or r["total"] != 2 * p["rounds"]:
            raise ValueError(f"failed comparison {r}")
        if (
            build.sha(path) != p["input_sha256"]
            or build.sha(path_raw) != p["expected_output_sha256"]
        ):
            raise ValueError("drift in the corpus or reference")
    if os.sched_getaffinity(0) != allowed:
        raise ValueError("host affinity changed")


def attempt(out: Path, single: Path | None):
    """Build from scratch and run both cells with a cumulative deadline."""
    import gap_score as score

    start = time.monotonic()
    physical = single is None
    before = ideal.check_checkout(require_clean=physical, expected_fingerprint=build.PERFORMANCE)
    TARGET.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=TARGET) as temp:
        tmp = Path(temp)
        stamp = stage.compile_all(tmp)
        ideal.save_json(out / "build.json", stamp)
        with study.budget(start + 860):
            stage.stress(tmp, out)
        collect(out, tmp, physical, single, start + 860)
        if stage.digests(tmp) != stamp["executables"]:
            raise ValueError("binaries changed")
        after = ideal.check_checkout(require_clean=physical, expected_fingerprint=build.PERFORMANCE)
        if before != after or {**stage.inputs(), "executables": stage.digests(tmp)} != stamp:
            raise ValueError("source drift")
    ideal.save_json(
        out / "attempt.json",
        {
            "checkout": before,
            "physical": physical,
            "elapsed": time.monotonic() - start,
            "binaries_rechecked": True,
        },
    )
    result = score.read(out, before["head"], physical)
    ideal.save_json(out / "score.json", result)
    if time.monotonic() - start >= 890:
        raise TimeoutError("time exhausted")
    label = result["decision"]
    (out / "outcome.txt").write_text(label + "\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("out", type=Path)
    a.add_argument("--rehearse", type=Path, metavar="ONE_COPY")
    args = a.parse_args()
    attempt(args.out, args.rehearse)
