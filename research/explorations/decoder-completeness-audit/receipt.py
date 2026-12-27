"""Check recorded source identities without executing the separate Anneal trial."""

import hashlib
import json
import subprocess
from pathlib import Path

EARLIER = "ad6bd04c06062521ff2571cbf2544fb714f10ca6"
REV = "c0ead177d9d876f5e3b97d5b10f100faf3d9ad42"
ROOT = Path(__file__).resolve().parents[3]
PATH = "research/explorations/elimination-chain-production/anneal"


def blob(name, rev=REV):
    """Read from a pinned commit only."""
    return subprocess.check_output(["git", "show", f"{rev}:{PATH}/{name}"], cwd=ROOT)


def digest(data):
    """Match the receipt's byte digest."""
    return hashlib.sha256(data).hexdigest()


old = blob("receipt.json", EARLIER)
assert digest(old) == "9cc652baa60e03e966d8bd85d8a04f3f2fb9a47f6dc5bfbda1d45ec71f7a8d05"
prior = json.loads(old)
assert "Bridge" not in {s["module"] for s in prior["audit"]["sources"]}
assert blob("proof/Bridge.lean", EARLIER).splitlines().count(b"  sorry") == 3
assert b"elimLoopBridgePost" not in blob("proof/Spec.lean", EARLIER)
raw = blob("receipt.json")
assert digest(raw) == "9f031a35a61df34ab000e97476e4b4bed6aa62899231947fe3127ffa191d5e11"
d = json.loads(raw)
for report, replayed in [(prior, 7890), (d, 8104)]:
    assert report["status"] == "selected_unit_verified" and not report["taint_reasons"]
    assert report["audit"]["replayedDeclarations"] == replayed
    assert report["audit"]["kernelsPassed"] == ["con-ron"]
    assert sum(x["required"] and x["has_body"] for x in report["census"]) == 28
    assert [x["path"] for x in report["census"] if x["selected"]] == [
        x["path"] for x in d["selected"]
    ]
    assert not report["correspondence_provenance"]["applicable"]
    print("selected", len(report["selected"]), "of 28 required, replayed", replayed)
assert (
    b"elimLoopBridgePost p"
    in blob("proof/Spec.lean").split(b"def property (p : Program) : Prop :=")[1]
)
assert not any(line.strip() == b"sorry" for line in blob("proof/Bridge.lean").splitlines())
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
