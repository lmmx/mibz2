"""Check the compiled handshake for the withdrawn lent plan. No run, no admission."""
import hashlib
import json
import subprocess
import sys

import score

HISTORICAL = "242ba8d385c5a3c279c0451508086e2e9be8ee7930b554fb11bd61ac40dc9cab"


def main():
    plan = json.loads(score.REG.read_bytes())
    score.require(score.coop.registration_digest(plan) == HISTORICAL, "archive changed")
    score.coop.validate(plan)
    score.require(not score.cm.validate_measure(plan), "invalid historical grid")
    m = plan["measure"]
    child = score.HERE / "child.sh"
    subprocess.run(["git", "diff", "--exit-code", "--quiet", "HEAD", "--",
                    score.HERE.relative_to(score.ROOT), "src", "examples", "Cargo.toml",
                    "Cargo.lock", "rust-toolchain.toml"], check=True, cwd=score.ROOT)
    print("Archived plan, no ready authority", HISTORICAL)
    print("Current wrapper for validation only", hashlib.sha256(child.read_bytes()).hexdigest())
    for args in (("validate", "--arms", "other"), ("validate", "stock"),
                 ("child", "stock", "9", "corpora/wikidata.bz2")):
        result = subprocess.run([child, *args], cwd=score.ROOT, capture_output=True)
        score.require(result.returncode == 2 and not result.stdout, "invalid command accepted")
    subprocess.run(m["prepare"], cwd=score.ROOT, check=True)
    for batch in range(plan["batches"]):
        rounds = score.cm.batch_rounds(plan, batch)
        subprocess.run([
            m["ab"], "validate", "run", "target/flat-outq-withdrawn-validation.jsonl",
            "--arms", ",".join(m["arms"]), "--threads", ",".join(map(str, m["threads"])),
            "--rounds", str(len(rounds)), "--round-start", str(rounds.start),
            *m["args"], *m["files"],
        ], cwd=score.ROOT, check=True)
    for name in score.ARMS:
        reply = subprocess.check_output([child, "validate", "--arms", name], cwd=score.ROOT)
        score.require(reply == b"ab validate/1 parallel\n", f"invalid reply for {name}")
    for script in ("test_score.py", "test_admission.py", "admission.py"):
        subprocess.run([sys.executable, "-B", score.HERE / script], check=True)
    print("Compiled validation passed. Historical admission remains HOLD.")


if __name__ == "__main__":
    main()
