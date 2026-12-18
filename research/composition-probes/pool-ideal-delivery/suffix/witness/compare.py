"""Compare sorted multisets of *complete* evacuated suffixes before and after packing."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import evaluate
from evaluate import build, paid, stage

from analyse import require

STORE = """
#[doc(hidden)]
pub static SUFFIX_RECORDS: std::sync::Mutex<Vec<Vec<u16>>> = std::sync::Mutex::new(Vec::new());
"""


def instrument(kind: str, work: Path) -> Path:
    """Collect the suffix at its handover to the spelling loop in a private build."""
    root = stage.TARGET / kind
    shutil.copytree(root / "decoder", work / "decoder")
    for name in ("Cargo.lock", "Cargo.toml"):
        shutil.copyfile(root / name, work / name)
    (work / "src").mkdir()
    shutil.copyfile(HERE / "compare.rs", work / "src/main.rs")
    with (work / "decoder/src/lib.rs").open("a") as lib:
        lib.write(STORE)
    target = work / "decoder/src/open/out_tail_tour.rs"
    source = target.read_text()
    enter = source.index("fn evacuate_to_edges(")
    end = source.index("        pos\n    }", enter)
    sequence = (
        "suffix_words(&edges_buf[..pos.div_ceil(2)], pos)"
        if kind == "size"
        else "edges_buf[..pos].iter().map(|&c| u16::try_from(c).unwrap())"
    )
    capture = f"        crate::SUFFIX_RECORDS.lock().unwrap().push({sequence}.collect());\n"
    target.write_text(source[:end] + capture + source[end:])
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in {"CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"}
    }
    subprocess.run(
        ["cargo", "build", "--release", "--offline", "--locked"], cwd=work, env=env, check=True
    )
    return work / "target/release/pool-study"


def check(path: Path) -> dict:
    """Require identical complete words and count the exact live edge slots."""
    evaluate.configure()
    build.validate_inputs()
    record = json.loads((stage.TARGET / "build.json").read_text())
    require(record == stage.identity(), "changed input build")
    with TemporaryDirectory(dir=stage.TARGET) as name:
        tmp = Path(name)
        binaries = {k: instrument(k, tmp / k) for k in paid.KINDS}
        source = paid.study.corpus("vm", path, tmp)
        ref = source.with_name(paid.EXPECTED + ".raw")
        for kind, binary in binaries.items():
            subprocess.run(
                [str(binary), str(source), str(ref), str(tmp / kind / "words")],
                check=True,
                timeout=180,
            )
        require(build.sha(source) == paid.COMPRESSED and build.sha(ref) == paid.EXPECTED, "input")
        control = tmp / "control/words"
        require(control.read_bytes() == (tmp / "size/words").read_bytes(), "different suffixes")
        lengths = []
        with control.open("rb") as stream:
            while size := stream.read(4):
                count = int.from_bytes(size, "little")
                require(len(size) == 4 and count <= 900_000, "bad size")
                require(len(stream.read(2 * count)) == 2 * count, "short suffix")
                lengths.append(count)
        require(lengths, "no evacuated words")
        before, after = sum(lengths), sum((n + 1) // 2 for n in lengths)
        return {
            "build": record,
            "counter_binaries": {k: build.sha(p) for k, p in binaries.items()},
            "corpus": paid.COMPRESSED,
            "expected": paid.EXPECTED,
            "multiset_sha256": build.sha(control),
            "suffixes": len(lengths),
            "odd": sum(n % 2 for n in lengths),
            "words": before,
            "packed_slots": after,
            "avoided_slot_bytes_per_direction": 4 * (before - after),
        }


if __name__ == "__main__":
    print(json.dumps(check(Path(sys.argv[1])), indent=2))
