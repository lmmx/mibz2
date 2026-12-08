"""Append the family rows to frontier/atlas/catalog.json with exact commit:path sources.

Usage: python3 apply.py [--check]. The source commit is the commit that added the receipt
(each was added once and never modified). Refuses if a receipt is already referenced by the
catalogue or a valuation record, if an id collides, or if the receipt changed after it was added.
"""
import glob, json, os, subprocess, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from families import FAMILIES  # noqa: E402

ROOT = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True).stdout.strip()
CAT = os.path.join(ROOT, "frontier/atlas/catalog.json")


def git(*a):
    return subprocess.run(["git", "-C", ROOT, *a], capture_output=True, text=True, check=True).stdout.strip()


def unimported():
    cat = open(CAT).read()
    vals = "".join(open(f).read() for f in glob.glob(os.path.join(ROOT, "frontier/atlas/valuations/*.md")))
    out = []
    for d in ("products", "constructors"):
        for f in sorted(glob.glob(os.path.join(ROOT, f"frontier/atlas/{d}/*.md"))):
            b = os.path.basename(f)[:-3]
            if b != "README" and b not in cat and b not in vals:
                out.append(os.path.relpath(f, ROOT))
    return out


def main():
    check = "--check" in sys.argv
    cat = json.load(open(CAT))
    paths = [p for p, _, _ in FAMILIES]
    ids = [i for _, i, _ in FAMILIES]
    assert len(set(paths)) == len(paths) and len(set(ids)) == len(ids), "duplicate path or id"
    existing = {f["id"] for f in cat["families"]}
    assert not existing & set(ids), f"id collision: {existing & set(ids)}"
    todo = unimported()
    assert sorted(todo) == sorted(paths), f"set mismatch: missing {sorted(set(todo)-set(paths))} extra {sorted(set(paths)-set(todo))}"
    rows = []
    for path, fid, note in FAMILIES:
        adds = git("log", "--diff-filter=A", "--format=%H", "--", path).splitlines()
        last = git("log", "-1", "--format=%H", "--", path)
        assert len(adds) == 1 and adds[0] == last, f"{path}: added {adds}, last {last}"
        git("cat-file", "-e", f"{last}:{path}")
        rows.append({"id": fid, "source": {"commit": last, "path": path}, "note": note})
    print(f"{len(rows)} family rows ({sum(p.startswith('frontier/atlas/products/') for p in paths)} products, "
          f"{sum(p.startswith('frontier/atlas/constructors/') for p in paths)} constructors)")
    if check:
        return
    cat["families"].extend(rows)
    with open(CAT, "w") as fh:
        json.dump(cat, fh, indent=2)
        fh.write("\n")


if __name__ == "__main__":
    main()
