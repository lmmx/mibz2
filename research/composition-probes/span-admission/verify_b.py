"""Run from root, with the four VM build trees at the supplied directory."""
import hashlib
import io
import itertools
import json
from pathlib import Path
import subprocess
import sys
import tarfile

from inputs import HERE, PLAN

plan = json.loads((HERE/"review-copy.json").read_bytes())
orig = json.loads(PLAN.read_bytes())
assert plan["decision_rule"] == orig["decision_rule"]
assert plan["measure"]["threads"] == orig["measure"]["threads"] == [2, 10]
assert plan["budget_seconds"] == orig["budget_seconds"] == 2400
assert plan["rounds_per_batch"]*plan["batches"] == 60
old = "3296d63a88043ac4aedf594cb8c2106e698264b1:research/composition-probes/stream-critpath/i9/"
for name in ("score.py", "validate.py", "child.sh"):
    assert subprocess.check_output(["git", "show", old+name]).replace(b"stream-critpath", b"span-admission") == (HERE/"i9"/name).read_bytes()
base = plan["roles"]["baseline"]
pin = plan["roles"]["candidate"]
def git(*argv):
    return subprocess.check_output(["git", *argv])
assert git("diff", "--name-only", "3eaa17ed17aa89d7811fdbe40ef11064ca636e23", pin, "--", "src") == b"src/stream_composed.rs\n"
assert git("diff", "--name-only", pin, "HEAD", "--", "src") == b""
print("Same decision, budget, scorer, validation and child dispatch apart from recipe name.")
print("Admission delta against #4233 confined to src/stream_composed.rs.")
harness = set()
profiles = {}
for role, layout in itertools.product(("stock", "cand"), "DJ"):
    home = Path(sys.argv[1]) / f"{role}-{layout}"
    source = base if role == "stock" else pin
    files = set()
    with tarfile.open(fileobj=io.BytesIO(git("archive",source,"src","Cargo.toml","Cargo.lock","rust-toolchain.toml"))) as tar:
        for f in tar:
            if f.isfile():
                assert (home/f.name).read_bytes() == tar.extractfile(f).read(), f.name
                files.add(f.name)
    assert all(str(x.relative_to(home)) in files for x in (home/"src").rglob("*") if x.is_file())
    harness.add(hashlib.sha256((home/"examples/ab.rs").read_bytes()).hexdigest())
    release = home/"target/release"
    flags = [] if layout=="D" else plan["jcc32"].split()
    for target in ("lib-mibz2", "example-ab"):
        path, = (release/".fingerprint").glob(f"mibz2-*/{target}.json")
        f = json.loads(path.read_text())
        assert f["rustflags"] == flags
        settings = [f[k] for k in ("rustc","profile","features","target")]
        assert profiles.setdefault(target, settings) == settings
    digest = hashlib.sha256((release/"examples/ab").read_bytes()).hexdigest()
    log = HERE/("vm" if role=="stock" else "vm-b")/f"{role}-{layout}.txt"
    assert digest == log.read_text().splitlines()[-1].split()[0]
    print(role, layout, source, digest, flags)
assert len(harness) == 1
print("Matching harness SHA256", harness.pop())
