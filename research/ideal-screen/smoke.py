"""Exercise every supported arm against independently generated concatenated bzip2 streams."""
import bz2
import hashlib
import itertools
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def main(binary):
    first = b'{"id":"Q23","label":"alpha","P31":3,"lang":"en"}\n' * 10000
    second = bytes(range(256)) * 600
    output = first + second
    digest = hashlib.sha256(output).hexdigest()
    plan = None
    with tempfile.TemporaryDirectory() as tmp:
        corpus = Path(tmp) / "multi.bz2"
        corpus.write_bytes(bz2.compress(first, 1) + bz2.compress(second, 1))
        for size in (0, 1, 2):
            for parts in itertools.combinations("SMRD", size):
                arm = "".join(parts) or "none"
                command = [binary, corpus, "8", arm, digest]
                row = json.loads(subprocess.check_output(command, timeout=60))
                assert row["arm"] == arm and row["termination"] == "success"
                assert row["hash"] == digest and row["out"] == len(output)
                actual_plan = [row[k] for k in ("threads", "window", "lazy", "service", "pipelined")]
                if plan is None:
                    plan = actual_plan
                assert actual_plan == plan
                blocks = row["blocks"]
                assert blocks > 2
                for part, counts in zip("SMR", row["real_replay_smr"], strict=True):
                    assert counts == ([0, blocks] if part in parts else [blocks, 0])
                assert row["discarded_bytes"] == (len(output) if "D" in parts else 0)
                assert len(row["store_bytes_smr"]) == 3 and all(b > 0 for b in row["store_bytes_smr"])
                for idx, part in enumerate("SM"):
                    if part in parts:
                        assert row["lock_acquires_sm"][idx] == 0
                        assert row["frozen_lock_free_sm"][idx] is True
        for arm, expected in [("D", "0" * 64), ("C", digest), ("E", digest)]:
            invalid = subprocess.run([binary, corpus, "8", arm, expected], capture_output=True, timeout=60)
            assert invalid.returncode != 0 and not invalid.stdout
    print(f"11 arms passed, SHA-256 {digest}, plan {plan}")


if __name__ == "__main__":
    main(sys.argv[1])
