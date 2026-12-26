"""Prepare immutable executable receipts and one joined input outside ab's timers."""

from __future__ import annotations

import argparse
import fcntl
import json
import shutil
import subprocess
import tempfile
from contextlib import contextmanager
from pathlib import Path

from assemble import REPO, compile_ab, digest, read
from parity import audit, require
from roles import FILES, FROZEN, LABELS, X1_NAME, X4, X4_NAME, check_role


@contextmanager
def locked(folder):
    folder.mkdir(parents=True, exist_ok=True)
    with (folder / "prepare.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        yield
        fcntl.flock(lock, fcntl.LOCK_UN)


def manifest(folder):
    return "".join(f"{digest(folder / name)}  {name}\n" for name in ("ab", "parity.json"))


def publish(stage, folder, label, frozen):
    # Only a completed, validated executable and its own disassembly travel
    # to the cache. An interruption in cargo cannot leave a ready entry.
    record = audit(stage)
    check_role(label, record, frozen)
    tmp = stage / "ready"
    tmp.mkdir()
    for name in ("ab", "parity.json"):
        (stage / name).rename(tmp / name)
    (tmp / "manifest").write_text(manifest(tmp))
    for path in tmp.iterdir():
        path.chmod(0o555 if path.name == "ab" else 0o444)
    tmp.rename(folder)


def executable(base, label, frozen):
    dest = base / label
    role, layout = LABELS[label]
    with locked(base):
        if not dest.exists():
            with tempfile.TemporaryDirectory(dir=base) as d:
                stage = Path(d)
                compile_ab(stage, layout, role, frozen["design"])
                publish(stage, dest, label, frozen)
        require(manifest(dest) == (dest / "manifest").read_text(), "damaged cache")
        record = json.loads((dest / "parity.json").read_bytes())
        require(record["executable"] == digest(dest / "ab"), "wrong executable")
        check_role(label, record, frozen)
        # Check the actual cached binary accepts the exact arm.
        check = subprocess.check_output([dest / "ab", "validate", "--arms", "mibz2-whole"])
        require(check == b"ab validate/1 parallel\n", "wrong ab protocol")
    return dest


def stamp(file):
    # Include the change time. A replacement with restored mtime also fails.
    return subprocess.check_output(["stat", "-c", "%s/%d/%i/%y/%z", file], text=True)


def join(base, root=REPO):
    descriptor = root / X4_NAME
    member = root / X1_NAME
    with locked(base):
        require(digest(descriptor) == FILES[X4_NAME], "changed x4 descriptor")
        require(digest(member) == FILES[X1_NAME], "changed Wikidata member")
        names = descriptor.read_text().splitlines()
        require(names == [X1_NAME] * 4, "noncanonical x4")
        dest = base / "joined"
        file = dest / "wikidata-x4.bz2"
        if not dest.exists():
            with tempfile.TemporaryDirectory(dir=base) as d:
                tmp = Path(d) / "ready"
                tmp.mkdir()
                joined = tmp / file.name
                with joined.open("xb") as out:
                    for _ in names:
                        with member.open("rb") as src:
                            shutil.copyfileobj(src, out)
                require(digest(joined) == X4 and joined.stat().st_size == 47_419_732, "wrong join")
                joined.chmod(0o444)
                (tmp / "stat").write_text(stamp(joined))
                tmp.rename(dest)
        require(digest(file) == X4 and (dest / "stat").read_text() == stamp(file), "damaged join")
        return file


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("pin")
    p.add_argument("label", choices=[*LABELS, "join"])
    args = p.parse_args()
    require(read("git", "rev-parse", "HEAD") == args.pin, "wrong checkout")
    base = REPO / "target/sq-i9" / args.pin
    if args.label == "join":
        join(base)
    else:
        frozen = json.loads(FROZEN.read_bytes())
        executable(base, args.label, frozen)
        if (REPO / X1_NAME).is_file():
            join(base)
    require(read("git", "rev-parse", "HEAD") == args.pin, "checkout moved")


if __name__ == "__main__":
    main()
