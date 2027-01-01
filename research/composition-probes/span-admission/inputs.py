"""Inputs and expectations from the old plan and immutable #4233 hashes."""
from pathlib import Path
import hashlib
import json

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PLAN = ROOT / "bench/cooperative/bench-stream-critpath-i9.json"
HASH = dict(zip(
    "wikidata wikidata-x4 text runs pattern pattern-gen records random onebyte".split(),
    "a8830caee5c511a6 0bb184f44d120804 fc777964fd9417b8 2327458fba6bc7db ef99ff17b498f7af 7a63ce698ad422c9 077c6c54f38afda7 bb2c86aa2b3fdab2 1aa4610b00f53f56".split(),
    strict=True,
))


def files(stream=False):
    paths = {}
    for rel, sha in json.loads(PLAN.read_text())["measure"]["files"].items():
        path = ROOT / rel
        name = path.stem
        if name == "pattern-gen":
            path = HERE / "i9/pattern-gen.bz2"
        if name == "wikidata-x4":
            path = ROOT / "corpora/wikidata-x4.bz2"
            sha = "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e"
            if not path.exists():
                path.write_bytes((ROOT / "corpora/wikidata.bz2").read_bytes() * 4)
        if stream:
            with path.open("rb") as f:
                assert hashlib.file_digest(f, "sha256").hexdigest() == sha, path
        else:
            assert hashlib.sha256(path.read_bytes()).hexdigest() == sha, path
        paths[name] = path
    assert paths.keys() == HASH.keys()
    return paths
