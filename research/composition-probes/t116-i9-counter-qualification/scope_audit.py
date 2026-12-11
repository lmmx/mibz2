"""Compare the stage-3 leaf filter with the stage-2 dynamic walk on pinned profiles."""

import gzip
import json
import re
import subprocess

PIN = "835e2a1e95ae44bf57f4985b070a4ce179675c51"
RESULTS = "research/composition-probes/t116-pinned-rust-screen/results/"
RUN = re.compile(r"<mibz2::open::lanes::Walk>::run::<([1-9][0-9]*)>")
HELPERS = {
    f"<mibz2::open::lanes::Walk>::{n}"
    for n in ("spill_word", "flush_full_chunk", "start")
}


def blob(name):
    return subprocess.check_output(["git", "show", f"{PIN}:{RESULTS}{name}"])


def audit_jumps(text, width):
    """A tail jump out of a walk root could erase it from the unwind chain."""
    active = None
    seen = set()
    external = []
    for line in text.splitlines():
        header = re.fullmatch(r"[0-9a-f]+ <(.+)>:", line)
        if header:
            active = header[1] if RUN.fullmatch(header[1]) else None
            if active:
                seen.add(int(RUN.fullmatch(active)[1]))
        if active:
            jump = re.search(r"\s(j\w+)\s+(.+)$", line)
            if jump and not re.fullmatch(
                r"[0-9a-f]+ <" + re.escape(active) + r"(?:\+0x[0-9a-f]+)?>", jump[2]
            ):
                external.append(line.strip())
    if seen != set(range(1, width + 1)):
        raise ValueError(f"missing walk roots for width {width}: {seen}")
    return external


def selected(name):
    return bool(RUN.fullmatch(name)) or name in HELPERS


def audit():
    profiles = json.loads(blob("summary.json"))
    widths = {}
    for width in (4, 8, 16):
        profiles_k = profiles[f"k{width}"]
        inner, whole = profiles_k["walk"], profiles_k["whole"]
        if inner["events"] != whole["events"] or any(inner["summary_minus_attributed"]):
            raise ValueError("walk profile does not conserve its self events")
        rows = {}
        for i, event in enumerate(inner["events"]):
            target = inner["totals"][i]
            intersection = sum(
                v[i] for f, v in inner["self_functions"].items() if selected(f)
            )
            observed = sum(
                v[i] for f, v in whole["self_functions"].items() if selected(f)
            )
            rows[event] = dict(
                inclusive=target,
                leaf=observed,
                omitted=target - intersection,
                outside_included=observed - intersection,
            )
        asm = gzip.decompress(blob(f"k{width}.asm.gz")).decode()
        widths[width] = {"events": rows, "external_root_jumps": audit_jumps(asm, width)}
    ratios = []
    for a, b in ((4, 8), (8, 16)):
        counts = [widths[k]["events"]["Ir"] for k in (a, b)]
        inc = counts[1]["inclusive"] / counts[0]["inclusive"]
        leaf = counts[1]["leaf"] / counts[0]["leaf"]
        ratios.append(
            dict(
                pair=f"{b}/{a}",
                inclusive=inc,
                leaf=leaf,
                relative_error=leaf / inc - 1,
                inside_F0=abs(leaf / inc - 1) <= 0.005,
            )
        )
    return {"stage2_pin": PIN, "widths": widths, "Ir_ratios": ratios}


if __name__ == "__main__":
    print(json.dumps(audit(), indent=2))
