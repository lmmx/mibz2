"""Second pass over locally available, pre-protocol branch histories.

Take a git rev-list --objects file as input. All selected blobs must
be present locally, including objects named in --missing=print-info.
See precedents.md for snapshot selection and limitations.
"""

import argparse
from hashlib import sha256
from pathlib import Path
import subprocess

from history import BASE, EXT, PIN, TERMS, scan

SCRIPTS = (".sh", ".diff", ".patch", ".inc", ".s", ".S", ".asm", ".jl", ".zig", ".d", ".cu")
AUXILIARY = {
    "pr-preview",
    "state",
    "current",
    "archive",
    "channel",
    "lease.toml",
    "manifest.md",
    "llms.txt",
    "llms-full.txt",
}
# Look for the state or invariant as well as the name it might go under.
MORE = {
    "H1": ("selector|50.symbol", "last.slot|last.lookup|seam|residual|carry.over|handover"),
    "H3": ("literal|huffman|symbol", "rebased|sign.plane|sign.coded|most significant bit"),
    "H4": ("table|selector|canonical", "table.signature|block.boundary|between blocks"),
    "M1": ("thick|thin|digit", "no exception|whole mask|safe.word|word.interior|four zero"),
    "M2": ("symbol.?2|rank.?one|rank.?1|four swap", "streak|parity|histogram|identity"),
    "P1": (
        "thin|emit|scatter",
        "thin prefix|thin ordinal|event ordinal|per.run ordinal|rank event",
    ),
    "P2": ("singleton|non.unit|unit.run|width.one", "sequence|tape|exception|implicit|streak"),
    "P3": ("bucket|queue|rank|monotone", "page transition|page jump|high byte|carry stream"),
    "I2": ("left (?:child|operand|prefix)|tape tail", "extend|suffix|copy|last put"),
    "I3": ("terminal|solved span|tails", "both sides|both.*tag|meeting|discharg|contact|instant"),
    "W1": (
        "seal|span|epoch|ticket|split",
        "speciali.ed fill|size class|fixed width|width class|width stream|narrow and wide",
    ),
    "V1": ("incoming|landing|predecessor|successor", "relocat|divert|adjacent|neighbou?r|mail"),
    "V2": ("retained|rank|colour|color", "involution|xor.*set|set.swizz|cache.set"),
    "S2": (
        "long|spelling|word",
        "rounded vector|rounded cop|slack|forward store|tail guard|writable guard",
    ),
    "S3": ("page|segment", "length sum|proof of room|unread limit|exact output|check once"),
    "R2": ("crc|quartet|rle1", "restart|back up|roll back|resume|prefix.*hit|clean prefix"),
    "R3": ("crc|reduction|fold", "across calls|across tiles|partial group|defer|carry.*lane"),
}


def parse(lines):
    """Read rev-list paths. Keep ordinary object lines and deferred blob paths."""
    for line in lines:
        key, _, name = line.rstrip("\n").partition(" ")
        if key.startswith("?"):
            if not (name.startswith("path=") and name.endswith(" type=blob")):
                continue
            key, name = key[1:], name[5:-10]
        if not name.endswith(EXT + SCRIPTS):
            continue
        if name.split("/")[0] in AUXILIARY or "llms-full." in name:
            continue
        if len(key) != 40 or any(c not in "0123456789abcdef" for c in key):
            raise ValueError(key)
        yield key, name


def run(manifest, out):
    """Audit additional histories and broaden the search on the original pins too."""
    old = subprocess.check_output(["git", "rev-list", "--objects", PIN, BASE], text=True)
    names = dict(parse(old.splitlines()))
    with manifest.open() as f:
        for key, name in parse(f):
            names.setdefault(key, name)
    names = dict(sorted(names.items()))
    terms = dict(TERMS)
    for key, (x, y) in MORE.items():
        a, b = terms[key]
        terms[key] = (a + "|" + x, b + "|" + y)
    digest = sha256("".join(k + "\n" for k in names).encode()).hexdigest()
    print(len(names), "SHA-256 of sorted blob IDs", digest, flush=True)
    scan(out, names, terms)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    run(args.manifest, args.out)
