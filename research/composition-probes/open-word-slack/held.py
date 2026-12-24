"""Build the held-out corpus without rebuilding or changing the timed binary."""
import hashlib
import json
import runpy
from pathlib import Path

work = Path("target/open-word-slack")
spec = json.loads(Path("bench/wikidata.json").read_text())
spec["windows"] = spec["windows"][6:]
helper = runpy.run_path("research/foundations/checkpoint-20261213/src/corpus.py")
data = b"".join(helper["corpus"](spec, work))
helper["check"]((work / "train.bz2").read_bytes() + data, spec["corpus_sha256"])
(work / "held.bz2").write_bytes(data)
print(hashlib.sha256(data).hexdigest())
