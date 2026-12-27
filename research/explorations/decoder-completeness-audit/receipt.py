"""Check recorded source identities without executing the separate Anneal trial."""

import hashlib
import json
import subprocess
from pathlib import Path

REV = "c0ead177d9d876f5e3b97d5b10f100faf3d9ad42"
ROOT = Path(__file__).resolve().parents[3]
PATH = "research/explorations/elimination-chain-production/anneal"


def blob(name):
    """Read from the pinned commit only."""
    return subprocess.check_output(["git", "show", f"{REV}:{PATH}/{name}"], cwd=ROOT)


def digest(data):
    """Match the receipt's byte digest."""
    return hashlib.sha256(data).hexdigest()


raw = blob("receipt.json")
assert digest(raw) == "9f031a35a61df34ab000e97476e4b4bed6aa62899231947fe3127ffa191d5e11"
d = json.loads(raw)
assert d["status"] == "selected_unit_verified" and not d["taint_reasons"]
assert len(d["selected"]) == 18 and "eliminate_narrow_raw" in d["scope"]["roots"]
assert digest(blob("src/lib.rs")) == d["sources"][0]["sha256"]
audit = d["audit"]
assert not audit["sorryDeclarations"]
hashes = {s["module"]: s["sourceSha256"] for s in audit["sources"]}
for name in [
    "WordIETMirror",
    "Spec",
    "ElimCore",
    "ElimLoop",
    "ElimHelpers",
    "ElimSteps",
    "Bridge",
    "Proof",
]:
    code = blob(f"proof/{name}.lean")
    assert hashes[name] == digest(code)
    if name == "WordIETMirror":
        assert code == (ROOT / "research/lean-bwt/LeanBwt/WordIETMirror.lean").read_bytes()
    print(name, digest(code))
print(d["status"], len(d["selected"]), audit["kernelsPassed"], audit["replayedDeclarations"])
print(d["deferred"])
