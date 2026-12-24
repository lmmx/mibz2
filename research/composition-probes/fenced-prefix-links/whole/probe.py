"""Second, untimed diagnostic. Isolate refusals and test actual absorbed edits."""

import bz2
import hashlib
from pathlib import Path
import subprocess
import sys

from cases import ROOT, SUITE, run
from export_utils import sub


def install(dest):
    """Trace exact reason and edited prefix ownership in the instrumented export only."""
    p = dest / "src/open/interval_rle.rs"
    assert (
        dest.parent == ROOT / "target"
        and (dest / "probe-export").is_file()
        and not (dest / ".git").exists()
    )
    s = p.read_text()
    s = sub(
        s,
        "        return None;\n    }\n\n    // 6. Apply count-only",
        """        eprintln!("before {n} {m} {decline_reason}");
        return None;
    }

    // 6. Apply count-only""",
    )
    s = sub(
        s,
        "        o.lens.truncate(saved_codes);",
        """        eprintln!("edit {n} {m} {decline_reason} {saved_codes} {} {stop} {nhits}", o.lens.len());
        o.lens.truncate(saved_codes);""",
    )
    p.write_text(s)
    p = dest / "src/open/out_tail_tour/program/fenced.rs"
    s = p.read_text()
    s = sub(
        s,
        "        let end = planned?;",
        """        if planned.is_none() { eprintln!("refused {n} {m} {v}"); }
        let end = planned?;""",
    )
    s = sub(
        s,
        "        result?;",
        """        if result.is_none() {eprintln!("cycle {n} {m} {v}");}
        result?;
        let mut merged=0;let mut inner=0;let mut by_len=[0usize;5];
        for &(row,old) in &o.rle_meta.revert {
            let code=(old>>bits) as usize;
            if (256..PREFIX).contains(&code) && self.widths[code]>1 {
                merged+=1;
                by_len[usize::from(self.widths[code])]+=1;
                inner+=usize::from(o.rle_meta.hits.iter().any(|h|h.row as usize==row&&h.j>0));
            }
        }
        eprintln!("owned {} {merged} {inner} {} {} {}",o.rle_meta.revert.len(),by_len[2],by_len[3],by_len[4]);""",
    )
    p.write_text(s)


def active(root):
    """Keep one real Open block and its leading short block, then change seam patterns."""
    first = SUITE["wikidata"].read_bytes()[:968019]
    w = root / "window.bz2"
    w.write_bytes(first)
    a = root / "active.bz2"
    cut = root / "cut"
    subprocess.run(
        [
            "rustc",
            "+1.99.1",
            "--edition=2021",
            "-O",
            "--extern",
            f"mibz2={root / 'libstock.rlib'}",
            ROOT / "examples/cut.rs",
            "-o",
            cut,
        ],
        check=True,
    )
    subprocess.run([cut, w, a, "2"], check=True)
    raw = a.read_bytes()
    assert (
        hashlib.sha256(raw).hexdigest()
        == "fc3ac235cf13db943d9d5d8ed4c670ec36cc5d025000099eab921d1e5d20e52a"
    )
    yield "active", a, 160
    # A sparse quartet followed by a descending sequence of layers.
    # When the count belongs to a jump it is at command offset one.
    x = bytearray(bz2.decompress(raw)[:845000])
    for letter in b"$:Ee12ibo":
        for j, seq in enumerate([b"C54", b"DtB", b"c9", b"4"]):
            m = 1000 + (letter * 4 + j) * 1234
            z = b"~/" + bytes([letter]) * (seq[0] + 4) + seq[1:] + b"~:"
            x[m : m + len(z)] = z
    f = root / "isolated.bz2"
    f.write_bytes(bz2.compress(x))
    yield "isolated", f, 16
    plain = bz2.decompress(raw)
    # A count byte '4' can be prepended to by a '1' literal. The
    # interrupted run guard must still reject a count equal to '1'.
    for tag, runlen in (("absorbed", 56), ("collision", 53), ("zero", 4)):
        x = bytearray(plain[:-30_000])
        for i in range(300, 800_000, 2221):
            x[i : i + runlen + 4] = b"!~" + b"1" * runlen + b"0~"
        f = root / (tag + ".bz2")
        f.write_bytes(bz2.compress(bytes(x), 9))
        yield tag, f, 12


def trace(root):
    """Profile stock-equivalent direct attempts separately from timing."""
    for tag in ["wikidata", "distinct"]:
        print("start", tag, file=sys.stderr, flush=True)
        print(run(root, "audit", SUITE[tag], tag, 4), end="", flush=True)
    for tag, path, n in active(root):
        print("start", tag, file=sys.stderr, flush=True)
        print(run(root, "audit", path, tag, 1), end="", flush=True)
        print("start", "mut-" + tag, file=sys.stderr, flush=True)
        print(run(root, "mutate", path, tag, n), end="", flush=True)


def summary(path):
    """Report every real decline and every merge shape that required a count edit."""
    data = {}
    for l in path.read_text().splitlines():
        key, *args = l.split()
        if key == "start":
            tag = args[0]
            bucket = data[tag] = [0] * 10
        elif key == "owned":
            for i, v in enumerate(map(int, args)):
                bucket[i] += v
        elif key == "wired":
            bucket[6] += 1
        elif key == "captured":
            bucket[7] += 1
        elif key == "program":
            bucket[8] += 1
            bucket[9] += int(args[-1])
        elif key in ("before", "edit", "cycle", "refused"):
            if tag in ("wikidata", "distinct"):
                print(tag, l)
        elif key == "complete":
            continue
        else:
            raise ValueError(l)
    print("case edited merged internal pairs triples fours wired captured attempts accepted")
    for name, row in data.items():
        print(name, *row)


if __name__ == "__main__":
    {"trace": trace, "install": install, "summary": summary}[sys.argv[1]](
        Path(sys.argv[2]).resolve()
    )
