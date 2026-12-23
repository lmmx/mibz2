"""Private 0.5.31 builds for the route check. No changes to root sources."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess as sp

import stage

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DEST = ROOT / "target" / "flat-direct"
BASE = "36f630fede3cc69cb7c5995becd1f69a59a372b8"
ARMS = ("stock", "spell", "carried", "lifetime", "project")
WIKI = ROOT / "corpora" / "wikidata.bz2"
X4 = WIKI.with_name("wikidata_x4.bz2")
OUTPUT = {
    WIKI: "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf",
    X4: "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf",
}


def rewrite(path, *pairs):
    txt = path.read_text()
    for old, new in pairs:
        txt = stage.replace_once(txt, old, new, f"{path}: {old[:70]}")
    path.write_text(txt)


def before(path, old, new):
    rewrite(path, (old, new + "\n" + old))


def sha(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def count(src, arm):
    f = src / "placed" / "contiguous.rs"
    before(f, "            buf.pre.reserve(n.saturating_sub(buf.pre.len()));",
           "            crate::probe::log(3, n.saturating_sub(buf.pre.len()));")
    before(f, "        Some(Plan {", """        crate::probe::log(0, 1);
        crate::probe::log(1, buf.pre.len());
        crate::probe::log(2, buf.runs.len());""")
    before(f, "        // A literal block is already contiguous.",
           "        crate::probe::log(11, dst.len());")
    if arm in ("carried", "lifetime", "project"):
        before(src / "open" / "out_tail_tour.rs", "        self.status = st.status;",
               """        if ok {
            crate::probe::log(4, 1);
            crate::probe::log(5, n);
        }""")
        before(src / "open.rs", "        self.open.tour.status = Status::Armed(k);",
               "        crate::probe::log(6, 1);")
    if arm != "project":
        before(f, "        let len = rle::plan(&buf.pre, &mut buf.runs, k).ok()?;",
               """        crate::probe::log(7, buf.pre.len());""")
        before(f, "        // A literal block is already contiguous.",
               "        crate::probe::log(8, dst.len());")


def stage_direct(arm, census=False):
    if arm not in ARMS:
        raise ValueError(arm)
    tag = arm + ("-census" if census else "")
    out = DEST / tag
    sp.run(["git", "diff", "--exit-code", "--quiet", BASE, "--",
            "src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml",
            "research/composition-probes/open-first-pass-construction/patches.py",
            "research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py",
            "research/composition-probes/cross-stage-whole-output-survival/stage.py"],
           cwd=ROOT, check=True)
    stage.stage_arm("stock" if arm in ("stock", "spell") else "full_wide",
                    out, fat_lto=True)
    shutil.copy2(ROOT / "README.md", out)
    src = out / "src"
    if arm == "spell":
        m = stage._load_module("survival", HERE.parent / "cross-stage-whole-output-survival/stage.py")
        assert sha(m.WS_B3MOVUPS) == "8d4b9feb2b62e34ce643db0aef153a123dfca806b9360b4f9b3b43e16ab28fdc"
        m.patch_c_and_e(src, with_c=False, with_e=True)
    if arm in ("lifetime", "project"):
        from connect import bridge
        bridge(src, arm == "project", census)
    if census:
        count(src, arm)
    before(src / "placed/contiguous/budget.rs", "    Some((dst, shape.workers))",
           "    crate::probe::WIDTH.store(shape.workers, std::sync::atomic::Ordering::Relaxed);")
    shutil.copy2(HERE / "direct.rs", src / "probe.rs")
    with (src / "lib.rs").open("a") as f:
        f.write("\nmod probe;\nfn main() { probe::main() }\n")
    return out


def build(arm, census=False):
    out = stage_direct(arm, census)
    exe = out / "probe"
    extra = ["--cfg", "census_direct"] if census else []
    sp.run(["rustc", "--edition=2021", "--cfg", 'feature="out-scratch-flat"', *extra,
            "-Copt-level=3", "-Clto=fat", "-Ccodegen-units=1",
            "--crate-name", "mibz2", "src/lib.rs", "-o", exe],
           cwd=out, check=True, env={**os.environ, "CARGO_PKG_VERSION": "0.5.31"})
    print(out.name, "binary", sha(exe), flush=True)
    return exe


def dump(exe, path, route):
    with sp.Popen([exe, path, route, "dump"], stdout=sp.PIPE, stderr=sp.PIPE) as child:
        digest = hashlib.file_digest(child.stdout, "sha256").hexdigest()
        msg = child.stderr.read().decode().strip()
        assert child.wait() == 0, msg
    return digest, {k: int(v) for k, v in (s.split("\t") for s in msg.splitlines())}


def witness(arm):
    digest, stats = dump(build(arm, True), X4, "service")
    print(arm, "output", digest)
    for key, val in stats.items():
        print(arm, key, val)
    assert digest == OUTPUT[X4] and stats["width"] == 10
    assert stats["placed"] == 838800784 and stats["plans"] == 1724
    if arm == "project":
        assert stats["projected_raw"] >= 0.90 * stats["raw"]
        assert stats["projected_raw"] + stats["late_scan"] == stats["raw"]


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("action", choices=["build", "witness"])
    p.add_argument("arms", nargs="+", choices=ARMS)
    args = p.parse_args()
    if not __debug__:
        p.error("Enable assertions")
    assert sha(WIKI) == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
    assert X4.read_bytes() == WIKI.read_bytes() * 4
    for a in args.arms:
        (build if args.action == "build" else witness)(a)
