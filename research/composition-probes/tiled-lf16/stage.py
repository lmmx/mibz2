"""Compile stock, checked distance and the two-byte oracle in one binary."""

import argparse
import subprocess as sp
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "b866e1585115acd455496a163506bbb72cd8bed1"
LF = "6672431cec8cfab90df8cbe67ec9a8d4b002f10a"
PREV = "research/composition-probes/lf-stop-distance"


def git(*args):
    return sp.check_output(["git", *args], cwd=ROOT)


def get(source):
    return git("show", f"{LF}:{PREV}/{source}").decode()


def local(name):
    return (HERE / name).read_text()


def kernel(bounded):
    s = get("stop.rs")
    step = s[s.index("#[inline(always)]") : s.index("#[inline(never)]")]
    step = step.replace("t: &[u32]", "t: &Pages").replace(
        "t[row as usize]", "t.read(row)"
    )
    step = step.replace("t.as_ptr(), e >> 8", "t.words.as_ptr().cast(), e >> 9")
    tail = s[s.index("    let mut rows:") : s.index("#[cfg(test)]")]
    assert tail.count("let delta = r - n;") == 2
    tail = tail.replace("let delta = r - n;", "let delta = r - stop;")
    tail = tail.replace("delta / Q", "(delta + cut) % S").replace(
        "delta % Q", "delta / S"
    )
    tail = tail.replace(
        "delta/Q stays the anchor ID", "delta%S stays the sorted anchor ID"
    )
    old = tail[tail.index("    for (i, &entry)") : tail.index("    out.resize")]
    tail = tail.replace(
        old,
        """
    for (i, &code) in codes.iter().enumerate() {
        let r = anchor(i);
        t.words[r] = code;
        t.base[r / TILE * PAGES + 511] = 0;
    }
    t.words.truncate(n);
    t.base.truncate(old);
""",
    )
    if bounded:
        entry = local("start.rs").replace("let n = t.words.len();", "let n = t.n;")
        entry = (
            entry[: entry.index("    let old = ")]
            + """
    let old = stop / TILE * PAGES;
    for (i,slot) in t.words[stop..stop+EXTRA].iter_mut().enumerate(){
        *slot=i as u16;
    }
    for (i,base) in t.base[old..old+EXTRA/128].iter_mut().enumerate(){
        let next = (i * 128 + S) % EXTRA;
        *base=((stop + next) as u32).wrapping_sub((i * 128) as u32);
    }
"""
            + entry[entry.index("    let anchor = ") :]
        )
        entry = entry.replace(
            "((stop + first - ANCHOR as usize) as u32) << 8",
            "(stop + first - ANCHOR as usize) as u32",
        )
        assert "<< 8" not in entry
        tail = tail.replace(
            "t.words.truncate(n);", "t.words[stop..stop+EXTRA].fill(0);"
        )
        tail = tail.replace(
            "t.base.truncate(old);", "t.base[old..old+EXTRA/128].fill(0);"
        )
        return (
            local("bounded.rs")
            + step[step.index("// In a fixed-width") :]
            + entry
            + tail
        )
    return local("pages.rs") + step + local("start.rs") + tail


def build(dest, bounded, paid, fast):
    dest = dest.resolve()
    if not dest.is_relative_to(ROOT / "target"):
        raise ValueError("use a fresh directory under target")
    dest.mkdir(parents=True)
    git("diff", "--quiet", BASE, LF, "--", "src", "Cargo.toml", "Cargo.lock")
    sp.run(
        ["tar", "-x"],
        input=git("archive", BASE, "src", "Cargo.toml", "README.md"),
        cwd=dest,
        check=True,
    )
    src = dest / "src"
    checked = get("stop.rs").replace(
        "pub(super) fn ramp_walk", "pub(crate) fn ramp_walk"
    )
    with (src / "bwt.rs").open("a") as f:
        f.write(
            "\nmod stop {\n"
            + checked
            + "\n}\npub(crate) use stop::ramp_walk;\npub(crate) mod pages;\n"
        )
    (src / "bwt").mkdir(exist_ok=True)
    (src / "bwt/pages.rs").write_text(
        kernel(bounded or paid) + (local("construct.rs") if paid else "")
    )
    if fast:
        assert paid
        run = sp.run(
            ["patch", "-s", "--fuzz=0", "-o", "-", str(HERE / "construct.rs")],
            input=local("fast.patch"),
            text=True,
            check=True,
            capture_output=True,
        )
        (src / "bwt/pages.rs").write_text(kernel(True) + run.stdout)
    if paid:
        with (src / "runs.rs").open("a") as f:
            f.write(
                "\nimpl Runs { pub(crate) fn page_counts(&self) -> &[u32;256]{ &self.counts } }\n"
            )
    prefix = get("driver.rs").split("#[inline(never)]")[0]
    clock = git("show", f"{BASE}:src/trace.rs").decode()
    prefix += (
        "\nconst UNREAD:u64=u64::MAX;\n"
        + clock[
            clock.index("pub fn thread_cpu_ns()") : clock.index(
                "/// A thread's `schedstat`"
            )
        ]
    )
    with (src / "lib.rs").open("a") as f:
        f.write("\n" + prefix + local("paid.rs" if paid else "driver.rs"))
    sp.run(
        [
            "rustc",
            "--edition=2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            "-Ctarget-cpu=haswell",
            "-Cllvm-args=-x86-branches-within-32B-boundaries",
            "--cfg",
            'feature="out-scratch-flat"',
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            "probe",
        ],
        cwd=dest,
        check=True,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("dest", type=Path)
    p.add_argument("--bounded", action="store_true")
    p.add_argument("--paid", action="store_true")
    p.add_argument("--fast", action="store_true")
    args = p.parse_args()
    build(args.dest, args.bounded, args.paid or args.fast, args.fast)
