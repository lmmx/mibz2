"""Before any samples, check generator identity and both compiled readers."""

import hashlib
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def verify(build, data):
    seen = set()
    checks = (HERE / "data/release/identity.jsonl").read_text().splitlines()
    for line in checks:
        row = json.loads(line)
        name = row["input"]
        if name in seen:
            continue
        seen.add(name)
        file = (
            ROOT / "corpora/wikidata.bz2" if name == "wiki" else data / (name + ".bz2")
        )
        with file.open("rb") as stream:
            digest = hashlib.file_digest(stream, "sha256").hexdigest()
        if digest != row["compressed"]:
            raise ValueError(f"input mismatch {file}")
        if (
            name != "wiki"
            and (HERE / (name + ".ab16")).read_text() != f"{digest}  {name}.bz2\n"
        ):
            raise ValueError(f"descriptor mismatch {name}")
        for role in ("stock", "recency"):
            exe = build / role / "target/release/examples/ab"
            env = {k: v for k, v in os.environ.items() if not k.startswith("AB_")}
            env["AB_SHA256"] = "1"
            for t in (1, 4, 10):
                out = json.loads(
                    subprocess.check_output(
                        [exe, "child", "mibz2", str(t), file], env=env
                    )
                )
                if (
                    out["err"]
                    or out["err_kind"] is not None
                    or any(out[k] != row[k] for k in ("out", "hash", "sha256"))
                ):
                    raise ValueError((role, t, name, out))
        print(name, digest, row["sha256"], flush=True)
    if seen != {"wiki", "text", "random", "records"}:
        raise ValueError("incomplete corpus gate")


if __name__ == "__main__":
    verify(*map(Path, sys.argv[1:]))
