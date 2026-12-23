"""Count distinct screen controls by the code in the executables actually timed."""
import argparse
import hashlib
import json
from pathlib import Path

from control_code import section
import screen


def compare(first, second):
    roots = {"screen": first, "paired": second}
    saved = {g: json.loads((screen.HERE / g / "builds.json").read_bytes()) for g in roots}
    report = {}
    for layout in screen.BUILDS:
        for arm in ("base", "RBS"):
            key = f"{layout}/{arm}"
            code, builds, metadata = {}, {}, []
            for g, root in roots.items():
                ident = saved[g][key].copy()
                exe = root / key / "block_screen"
                assert screen.sha(exe) == ident["exe"]
                code[g] = section(exe)
                builds[g] = dict(exe=ident.pop("exe"), parent=ident.pop("parent"))
                metadata.append(ident)
            assert metadata[0] == metadata[1]
            assert code["screen"] == code["paired"]
            report[key] = dict(builds=builds, text_bytes=len(code["screen"]),
                               text_sha256=hashlib.sha256(code["screen"]).hexdigest())
    return report


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("first", type=Path)
    ap.add_argument("second", type=Path)
    args = ap.parse_args()
    print(json.dumps(compare(args.first, args.second), indent=2))
