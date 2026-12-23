"""Regression check for both full-pipe deadlocks in the original runner."""
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from bench import run_child  # noqa: E402

PAYLOAD = """
import sys
sys.stdout.buffer.write(b'x' * 262144)
sys.stderr.buffer.write(b'y' * 262144)
sys.exit(int(sys.argv[1]))
"""


def test_capture():
    env = dict(os.environ)
    cmd = [sys.executable, "-c", PAYLOAD]
    result, user_ms, sys_ms = run_child([*cmd, "0"], env)
    assert result == "x" * 262144
    assert user_ms >= 0 and sys_ms >= 0
    try:
        run_child([*cmd, "7"], env)
    except RuntimeError as e:
        msg = str(e)
        assert "failed (7)" in msg
        assert "x" * 4096 in msg and "y" * 4096 in msg
        assert len(msg) < 9000
    else:
        raise AssertionError("missing nonzero exit")


if __name__ == "__main__":
    test_capture()
    print("Both 256 KiB streams captured, errors bounded")
