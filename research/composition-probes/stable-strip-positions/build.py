"""Prepare a disposable control/candidate source export. Never edit the checkout."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess as sp

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "935239c7f9eabd1a01b87fd8a29988d78bde0fb6"
UPSTREAM = "1e842bc17d6df7b4390ad546ab805a904e9376f2"
JCC = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
OSF = "src/open/endpoint/out_scratch_flat.rs"


def change(src, path, old, new):
    file = src / path
    text = file.read_text()
    if text.count(old) != 1:
        raise RuntimeError(f"{file}: expected a unique match for {old!r}")
    file.write_text(text.replace(old, new))


def outline(src):
    """Make simulation boundaries explicit. No edit inside an unsafe kernel."""
    change(src, OSF[:-3] + "/retained.rs",
           "#[inline(always)]\n#[allow(clippy::too_many_arguments)]\npub(super) fn rank_nodes_from_edges",
           "#[inline(never)]\n#[allow(clippy::too_many_arguments)]\npub(super) fn rank_nodes_from_edges")
    for path, functions in {
        "src/open.rs": ["    fn construct_ranks(", "    pub(crate) fn try_program_ranks("],
        OSF: ["    fn induced_out_scratch_flat_with<L: Links>(", "    fn assign_bottom("],
        "src/open/interval_rle.rs": ["pub(super) fn edited_length("],
        "src/open/out_tail_tour/program.rs": ["    fn record(", "    pub(in crate::open) fn capture("],
        "src/runs/ranks.rs": ["pub(crate) fn try_front("],
        "src/placed/contiguous.rs": ["    fn plan(", "    fn finish("],
    }.items():
        for fn in functions:
            change(src, path, fn, "#[inline(never)]\n" + fn)


def worker(src):
    # Only the two worker boundaries. Skip a prefix without running its
    # plan or finish. Validate the independently counted byte offset.
    path = "src/placed/contiguous.rs"
    for fn in ["    fn plan(", "    fn finish("]:
        change(src, path, fn, "#[inline(never)]\n" + fn)
    change(src, path,
           "let (mut at, mut seen, mut programs) = (0, 0, 0);",
           """let offset: usize = match range.start {
        0 => 0,
        217 => 105_300_074,
        _ => panic!("unexpected first block"),
    };
    let (mut at, mut seen, mut programs) = (offset, 0, 0);""")
    change(src, path, "        if i >= range.end {",
           "        if i < range.start { continue; }\n        if i >= range.end {")
    change(src, path, '{at} prefix bytes checked");',
           '{} bytes checked", at-offset);')


def fallback(src):
    change(src, "src/open.rs", """            k.avx2,
        );
        self.open.rle_meta.enabled = false;
        let (stats, root, bits) = built?;""", """            k.avx2,
        );
        self.open.rle_meta.enabled = false;
        let (stats, root, bits) = built?;
        eprintln!("older built {stats:?}");""")
    change(src, "src/placed/contiguous.rs",
           "let n = runs::front_compact(&b, &mut s.runs, k).ok()?;",
           """let n = runs::front_compact(&b, &mut s.runs, k).ok()?;
            if n >= 65536 {
                eprintln!("older front at {bit} max={} pos256={} literals={}", b.max_len,
                          b.syms.pos256.len(), b.syms.bytes.iter().filter(|&&x| x>1).count());
            }""")


def census(src):
    change(src, "src/open.rs", "let built = self.open.construct_ranks(ranks, work, k.avx2);",
           """let built = self.open.construct_ranks(ranks, work, k.avx2);
        crate::placed::contiguous::observe(ranks, built.as_ref().map(|x| x.0),
            self.open.edges.capacity(), self.open.bands.capacity());""")
    change(src, "src/placed/contiguous.rs",
           "self.syms = b.syms;\n                            return Some(Plan {",
           """SUCCESS.with(|x| x.set(true));
                            self.syms = b.syms;
                            return Some(Plan {""")
    append(src, "src/placed/contiguous.rs", "observe.rs")


def append(src, path, snippet):
    with (src / path).open("a") as out:
        out.write("\n" + (HERE / snippet).read_text())


def export(src, mode, arm):
    src.mkdir(parents=True, exist_ok=False)
    pin = UPSTREAM if arm in ("r4027", "w14027") else BASE
    with sp.Popen(["git", "archive", pin, "--", "src", "tests", "examples",
                   "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md",
                   "benches"], cwd=ROOT, stdout=sp.PIPE) as pack:
        sp.run(["tar", "-xC", src], stdin=pack.stdout, check=True)
        assert pack.wait() == 0
    if mode != "whole":
        append(src, "src/placed/contiguous.rs", "visit.rs")
        if mode == "worker":
            worker(src)
        if mode == "rle":
            import p3
            p3.diagnose(src, change, append)
        if mode == "fallback":
            fallback(src)
        if mode == "census":
            census(src)
            change(src, "src/placed/contiguous.rs", "// WITNESS", "report(i, p.len, accepted);")
        if mode == "sim":
            outline(src)
    if arm in ("w1", "w14027"):
        import w1
        w1.apply(src, change)
    elif arm in ("v91","v92","v91x","v92x"):
        import early_b
        early_b.install(src,change,append,mode,arm.removesuffix("x"))
        if arm.endswith("x"):
            assert mode=="census"
            import early_shadow
            early_shadow.install(src,change,append,arm.removesuffix("x"))
    elif arm in ("h81","k84","h81x","k84x"):
        import compact_guides
        compact_guides.install(src,change,append,mode,arm.removesuffix("x"))
        if arm.endswith("x"):
            assert mode=="census"
            import guides_shadow
            guides_shadow.install(src,change,append,arm.removesuffix("x"))
    elif arm in ("x72","c71","x72x","c71x"):
        import gaps
        gaps.install(src,change,append,mode,arm.removesuffix("x"))
        if arm.endswith("x"):
            assert mode=="census"
            import gaps_shadow
            gaps_shadow.install(src,change,append,arm.removesuffix("x"))
    elif arm in ("f01","f03","f01x","f03x"):
        import positions
        positions.install(src,change,append,mode,arm.removesuffix("x"))
        if arm.endswith("x"):
            assert mode=="census"
            import positions_shadow
            positions_shadow.install(src,change,append)
    elif arm in ("d04","d02","d04x","d02x"):
        import terminal
        terminal.install(src,change,append,mode,arm.removesuffix("x"))
        if arm.endswith("x"):
            assert mode=="census"
            import terminal_shadow
            terminal_shadow.install(src,change,append)
    elif arm in ("l14","l14x","l17","l17x"):
        import one_pass
        one_pass.apply(src,change,append,mode,arm.removesuffix("x"))
        if arm.endswith("x"):
            assert mode=="census"
            one_pass.audit(src,change,append)
    elif arm=="s10x":
        assert mode=="census"
        import s10,seal_shadow
        s10.apply(src,change,append)
        seal_shadow.inject(src,change,append)
    elif arm == "s10":
        import s10
        s10.apply(src,change,append)
    elif arm in ("q3","b4"):
        import rank_query
        rank_query.apply(src,change,append,arm)
    elif arm in ("q3x","b4x"):
        assert mode=="census"
        import rank_query,rank_shadow
        rank_query.apply(src,change,append,arm[:-1])
        rank_shadow.inject(src,change,arm[:-1])
    elif arm == "e7":
        import e7
        e7.apply(src, change, mode)
    elif arm == "z3":
        import z3
        z3.apply(src, change, mode)
    elif arm == "h10":
        import h10
        h10.apply(src, change, mode)
    elif arm == "h10aa":
        import h10
        h10.compare_cover(src, change, mode)
    elif arm == "p11":
        assert mode == "visit"
        import w1, p11_export
        w1.apply(src,change)
        p11_export.observe(src,change,append)
    elif arm not in ("stock", "r4027"):
        raise ValueError(arm)
    shutil.copy(HERE / "check.rs", src / "examples/strip_check.rs")
    if mode == "whole":
        change(src, "examples/strip_check.rs", '        "visit" => {',
               '        #[cfg(any())]\n        "visit" => {')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("arm")
    parser.add_argument("mode", choices=["whole", "visit", "census", "sim", "fallback", "rle", "worker"])
    parser.add_argument("layout", choices=["D", "J"])
    parser.add_argument("--export-only", action="store_true")
    args = parser.parse_args()
    name = f"{args.arm}-{args.mode}-{args.layout}"
    work = args.work.resolve()
    src = work / "src" / name
    export(src, args.mode, args.arm)
    if args.export_only:
        return
    env = os.environ.copy()
    for k in ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_BUILD_TARGET_DIR"]:
        env.pop(k, None)
    if args.layout == "J":
        env["RUSTFLAGS"] = JCC
    target = work / "build" / name
    out = work / "bin"
    out.mkdir(exist_ok=True)
    version = sp.check_output(["rustc", "-V"], env=env, cwd=src, text=True).strip()
    assert version.startswith("rustc 1.99.1 (58cf8f9c3 "), version
    print(f"{name}: {version} flags={env.get('RUSTFLAGS', '')}", flush=True)
    sp.run(["cargo", "build", "--locked", "--release", "--target-dir", target,
            "--example", "strip_check"], cwd=src, env=env, check=True)
    shutil.copy(target / "release/examples/strip_check", out / name)
    sp.run(["sha256sum", name], cwd=out, check=True)


if __name__ == "__main__":
    main()
