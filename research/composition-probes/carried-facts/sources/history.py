"""Search distinct historical file versions for operational precedents.

Python 3, git and ripgrep. Results are leads for manual inspection.
"""

from collections import Counter
from pathlib import Path
import argparse
import subprocess
import tempfile

BASE = "9ebec124a36cfb0286d43742515f06863ea182af"
PIN = "6efb039ecb2ed8d5ecc57b51a078aac3f16a36de"
EXT = (".rs", ".py", ".cpp", ".toml", ".lean", ".md", ".c", ".h", ".hpp", ".tsv", ".txt")
# Search both directions, allowing up to 90 intervening bytes after lowercasing.
TERMS = {
    "H1": (
        "selector|table (?:seam|transition)|group boundary",
        "cross.table|overshoot|outgoing|incoming|pair of table|transition table|tail (?:lut|table)|boundary (?:lut|table)",
    ),
    "H2": (
        "co.?issued|rank pair|near pair|literal pair|two (?:near|small)|two.literal|two.rank|pair32",
        "huff|tag|compos|shuffl|bank|rank",
    ),
    "H3": ("movemask|sign (?:bit|mask)|sign.bit|high.bit|top.bit", "literal|runa|huff|mtf|runb"),
    "H4": (
        "huff|selector|root table|code.?length vector",
        "prior block|last block|previous block|cross.block|inter.block|adjacent block|next block|cache.*table|reuse.*table",
    ),
    "M1": (
        "thin.only|thick.mask|thick bit|four runa|four digits|width certificate|no thick|thick.free",
        "mtf|symbol|thin|mask|word|64|rle|digit",
    ),
    "M2": (
        "four (?:consecutive )?(?:swaps|moves|rank|symbol)|rank.one|involution|rank.1",
        "mtf|move.to.front|shuffle|packet|four|cancel",
    ),
    "P1": (
        "thin|mtf|pass.?1",
        "local rank|local offset|bucket offset|local position|rank ticket|cursor.less|bucket cursor|pre.?assign",
    ),
    "P2": (
        "singleton|width.?(?:1|one)|unit.width|nonunit|exception tape",
        "exception|thin record|separate list|side (?:list|tape)|run stream|exceptional|exception offset",
    ),
    "P3": (
        "per.byte|bucket|rank|queue|epoch|flatq",
        "carry (?:list|event|plane)|delta.high|high.part|8.bit (?:rank|queue)|low.byte queue|256.row page|page change",
    ),
    "I1": (
        "bottom|terminal|assign_bottom",
        "tagged|coordinate|absolute start|at birth|last link|terminal offset|terminal position|prefix link|destructive update",
    ),
    "I2": (
        "flat tape|concatenat|tape tail|word tape|operand|put_inline",
        "append.only|adjacent|left prefix|reuse left|in.place|extend (?:it|the|left)|writable tail",
    ),
    "I3": (
        "eliminat|both tails|terminal|surviving node|induction",
        "contact|emit (?:the )?band|completed band|at birth|on.the.fly seal|early seal|as it (?:dies|finishes)|final coordinates",
    ),
    "W1": (
        "band|wir(?:e|ing)|seal",
        "width (?:bin|class|queue|stream|bucket)|by width|bucket.*width|width.special|classify.*width",
    ),
    "W2": (
        "band|wir(?:e|ing)|bottom",
        "destination order|dst order|increasing dest|destination.sorted|sorted by dst|ordered by dst|ordinal|tail overwrite",
    ),
    "V1": (
        "mailbox|predecessor slot|mate slot|adjacent slot|one.way|lower half|low.half|two halves",
        "predecessor|adjacent|successor|chase|landing|edge|wiring|mailbox|visit",
    ),
    "V2": (
        "colour|color|set conflict|cache.set|set.index|xor.fold|xor.swizzl",
        "retained|chase|epoch|permut|wire|relab|edge|rank",
    ),
    "V3": (
        "translation|shift.by.one|consecutive (?:ramp|rank)|unit shift|ramp|affine piece",
        "double.step|two.hop|two.step|pair.*edge|skip (?:a )?(?:visit|row)|translation by (?:one|1)|unit shift",
    ),
    "V4": (
        "literal pair|ascii pair|two ascii|two literal|packed literal|7.bit (?:code|literal)|pair of literal",
        "visit|tour|chase|lane|spell|page|tagged|u16",
    ),
    "S1": (
        "long (?:bit|flag|tag)|long.bit|tagged (?:long|code)|tag bit|type bit|high.bit|spare bit",
        "word|slot|code|spell|long|page|length",
    ),
    "S2": (
        "long|pb6|spelling|dictionary",
        "tail slack|readable tail|padded tail|guard bytes|round.{0,8}32|31.byte|overcopy|overread|copy padding",
    ),
    "S3": (
        "page|chase|lane|evacuat",
        "output bound|shadow width|raw length|width sum|output size|length reduction|spelled length|per.page length|preflight",
    ),
    "R1": (
        "clean (?:interior|word)|internal quartet|quartet.free|clean flag|word.clean|run.free (?:word|interior)|no.quartet",
        "page|word|dictionary|long|seam|crc|settle|summary",
    ),
    "R2": (
        "clean prefix|rollback|roll back|dirty (?:tile|vector|chunk)|resume|prefix crc|early.break",
        "crc|quartet|pclmul|rle1",
    ),
    "R3": (
        "unreduced|reduc.{0,6}later|across (?:tiles|chunks|pages)|defer.{0,6}reduction|adjacent (?:tiles|pages|chunks)|carry.{0,8}lane",
        "crc|quartet|pclmul|rle1|settle",
    ),
}


def search(out):
    """Collect nearby terms across distinct file versions for manual comparison."""
    objects = subprocess.check_output(["git", "rev-list", "--objects", PIN, BASE], text=True)
    names = dict(line.split(" ", 1) for line in objects.splitlines() if line.endswith(EXT))
    scan(out, names, TERMS)


def scan(out, names, terms):
    """Search a named set of git objects without checking out historic branches."""
    out.mkdir(parents=True, exist_ok=True)
    print("candidate objects", len(names), flush=True)
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        keys = root / "input"
        keys.write_text("\n".join(names) + "\n")
        dest = root / "files"
        dest.mkdir()
        num = 0
        with (
            keys.open("rb") as f,
            subprocess.Popen(
                ["git", "cat-file", "--batch"], stdin=f, stdout=subprocess.PIPE
            ) as proc,
        ):
            for key in names:
                name, kind, n = proc.stdout.readline().split()
                assert name.decode() == key
                body = proc.stdout.read(int(n))
                assert proc.stdout.read(1) == b"\n"
                if kind != b"blob":
                    continue
                text = b" ".join(body.lower().split())
                (dest / key).write_bytes(text)
                num += 1
        assert proc.returncode == 0
        print("unique versions", num, flush=True)
        patterns = root / "terms"
        specs = {
            k: f"(?:{a}).{{0,90}}(?:{b})|(?:{b}).{{0,90}}(?:{a})" for k, (a, b) in terms.items()
        }
        # Restrict wildcards in incidental secondary terms as well.
        specs = {k: s.replace(".*", ".{0,36}") for k, s in specs.items()}
        for k, s in specs.items():
            patterns.write_text(s + "\n")
            cmd = [
                "rg",
                "-j",
                "3",
                "--no-ignore",
                "--no-heading",
                "--with-filename",
                "-a",
                "-o",
                "--no-unicode",
                "-f",
                str(patterns),
                ".",
            ]
            found = subprocess.run(cmd, cwd=dest, stdout=subprocess.PIPE)
            assert found.returncode in (0, 1)
            matches = {}
            for line in found.stdout.decode(errors="replace").split("\n"):
                if not line:
                    continue
                key, excerpt = line.split(":", 1)
                obj = key.rsplit("/", 1)[-1]
                matches.setdefault(excerpt, (names[obj], obj))
            with (out / f"{k}.tsv").open("w") as f:
                for x, (p, h) in sorted(matches.items(), key=lambda row: row[1][0]):
                    print(p, h, x, sep="\t", file=f)
            print(
                k, len(matches), Counter(p.split("/")[0] for p, h in matches.values()), flush=True
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    search(parser.parse_args().out)
