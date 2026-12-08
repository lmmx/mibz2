"""Exercise all 16 S/C/M/R/D arms against concatenated streams covering Open four-lane and non-Open routes."""

import bz2
import hashlib
import itertools
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def keyed_records(id_every: int = 64, target_bytes: int = 850_000) -> bytes:
    """Deterministic OpenCells-admitted JSON-like records exercising four-lane forward walk."""
    labels = (
        b"alpha",
        b"beta",
        b"gamma",
        b"delta",
        b"epsilon",
        b"zeta",
        b"eta",
        b"theta",
        b"iota",
        b"kappa",
        b"lambda",
        b"mu",
    )
    state = 0x1234_5678
    chunks: list[bytes] = []
    total = 0
    i = 0
    while total < target_bytes:
        state = (state * 6364136223846793005 + 1442695040888963407) & 0xFFFF_FFFF_FFFF_FFFF
        label = labels[(state >> 33) % len(labels)]
        state = (state * 6364136223846793005 + 1442695040888963407) & 0xFFFF_FFFF_FFFF_FFFF
        p31 = (state >> 33) % 4
        line = (
            b'{"id":"Q'
            + str(i // id_every).encode()
            + b'","label":"'
            + label
            + b'","P31":'
            + str(p31).encode()
            + b',"lang":"en"}\n'
        )
        chunks.append(line)
        total += len(line)
        i += 1
    return b"".join(chunks)


def main(binary: str) -> None:
    """Run all 16 S/C/M/R/D arms plus invalid-arm checks against a mixed-route corpus."""
    open_stream = keyed_records(64)
    dense_stream = bytes(range(256)) * 600
    output = open_stream + dense_stream + open_stream
    digest = hashlib.sha256(output).hexdigest()
    plan = None
    c_rec_ref = None
    with tempfile.TemporaryDirectory() as tmp:
        corpus = Path(tmp) / "multi.bz2"
        corpus.write_bytes(
            bz2.compress(open_stream, 9)
            + bz2.compress(dense_stream, 1)
            + bz2.compress(open_stream, 9)
        )
        for size in (0, 1, 2):
            for parts in itertools.combinations("SCMRD", size):
                arm = "".join(parts) or "none"
                command = [binary, str(corpus), "8", arm, digest]
                row = json.loads(subprocess.check_output(command, timeout=60))
                assert row["arm"] == arm and row["termination"] == "success"
                assert row["hash"] == digest and row["out"] == len(output)
                actual_plan = [
                    row[k] for k in ("threads", "window", "lazy", "service", "pipelined")
                ]
                if plan is None:
                    plan = actual_plan
                assert actual_plan == plan
                blocks = row["blocks"]
                assert blocks > 2
                for part, counts in zip("SMR", row["real_replay_smr"], strict=True):
                    assert counts == ([0, blocks] if part in parts else [blocks, 0])
                c_rec = row["c_record"]
                c_timed = row["c_timed"]
                if c_rec_ref is None:
                    c_rec_ref = c_rec
                assert c_rec == c_rec_ref
                assert c_rec["admitted"] > 0 and c_rec["walk_lanes"] > 0
                if "C" in parts:
                    assert c_timed["constructed"] == 0
                    assert c_timed["replayed"] == c_rec["admitted"]
                    assert c_timed["refused_replayed"] == c_rec["refused"]
                    assert c_timed["replay_lanes"] == c_rec["walk_lanes"]
                    assert c_timed["replay_fallback"] == c_rec["walk_fallback"]
                    assert c_timed["replay_edge_copy_bytes"] > 0
                else:
                    assert c_timed["constructed"] == c_rec["admitted"] + c_rec["refused"]
                    assert c_timed["replayed"] == 0
                    assert c_timed["walk_lanes"] == c_rec["walk_lanes"]
                    assert c_timed["replay_lanes"] == 0
                assert row["discarded_bytes"] == (len(output) if "D" in parts else 0)
                assert len(row["store_bytes_scmr"]) == 4 and all(
                    b > 0 for b in row["store_bytes_scmr"]
                )
                for idx, part in enumerate("SCM"):
                    if part in parts:
                        assert row["lock_acquires_scm"][idx] == 0
                        assert row["frozen_lock_free_scm"][idx] is True
        for arm, expected in [("D", "0" * 64), ("E", digest), ("SCM", digest)]:
            invalid = subprocess.run(
                [binary, str(corpus), "8", arm, expected], capture_output=True, timeout=60
            )
            assert invalid.returncode != 0 and not invalid.stdout
    print(f"16 arms passed, SHA-256 {digest}, plan {plan}, c_record {c_rec_ref}")


if __name__ == "__main__":
    main(sys.argv[1])
