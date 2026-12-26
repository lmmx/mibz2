#!/usr/bin/env python3
"""Apply unchanged research overlays to an archive of the later, published reader."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import local
import stage

PIN = "1e842bc17d6df7b4390ad546ab805a904e9376f2"
PROGRAM = {
    **stage.INPUTS,
    "Cargo.toml": "9e09d63099ce9cde0d46d7ddf4dc03c232909d55",
    "src": "21260f95e33cbd7d04df306f2e98df055cf148c9",
    "tests": "0eba696d163a1c90ce1ec7b238318e60db943fe8",
}
FILES = {
    "base": "cc63ad92674c0ed0314024d6ddd3bc75b4b7b3c3",
    "s": "458b4e49420e981aded49aa8b71284351ac1aa9e",
}
CHECKS = [HERE.parent / p for p in ["s.patch", "team/t.patch", "admission/d.patch"]]


def test_reader(tree):
    """Check the two reader entry points without changing non-test execution."""
    # Both assertions are compiled only in the dedicated library tests.
    path = tree / "src/open.rs"
    code = path.read_text()
    for phrase in [
        "        let (mut stats, mut mark, mut bits) = self.construct_ranks(r, queues, k.avx2)?;",
        "                    (stats, mark, bits) = self\n                        .construct_ranks(r, queues, k.avx2)",
    ]:
        indent = phrase[: len(phrase) - len(phrase.lstrip())]
        code = stage.once(
            code,
            phrase,
            indent + "#[cfg(test)]\n" + indent + "assert!(!self.rle_meta.enabled);\n" + phrase,
        )
    path.write_text(code)
    path = tree / "src/settled_ranks_test.rs"
    s = stage.once(
        path.read_text(),
        "pub(crate) fn count(i: usize) {",
        """pub(crate) fn count(i: usize) {
    READER_FRONT[i].fetch_add(1,Ordering::SeqCst);""",
    )
    s = stage.once(
        s,
        "        assert_eq!(built, [ROUTES, ROUTES - 1]);",
        '        println!("spent walk expected and observed {built:?}");\n        assert_eq!(built, [ROUTES, ROUTES - 1]);',
    )
    path.write_text(s + "\n" + (HERE / "reader.rs").read_text())


def install(tree, arm, kind):
    """Apply one overlay to a verified archive and confirm its resulting blob."""
    ids = sp.check_output(
        ["git", "rev-parse", *(f"{PIN}:{p}" for p in PROGRAM)], cwd=stage.ROOT, text=True
    ).splitlines()
    if ids != list(PROGRAM.values()):
        raise ValueError(ids)
    clean = sp.check_output(["git", "archive", PIN, *PROGRAM, "README.md"], cwd=stage.ROOT)
    tree.mkdir(parents=True, exist_ok=False)
    sp.run(["tar", "-xf", "-"], input=clean, cwd=tree, check=True)
    env = {**os.environ, "GIT_CEILING_DIRECTORIES": str(tree.parent.resolve())}
    for patch in CHECKS:
        sp.run(["git", "apply", "--no-index", "--check", patch], env=env, cwd=tree, check=True)
    if arm == "s":
        sp.run(["git", "apply", "--no-index", CHECKS[0]], env=env, cwd=tree, check=True)
        shutil.copyfile(HERE.parent / "sparse.rs", tree / "src/open/sparse.rs")
    blob = sp.check_output(
        ["git", "hash-object", "src/open.rs"], cwd=tree, env=env, text=True
    ).strip()
    if blob != FILES[arm]:
        raise ValueError(blob)
    print("source", PIN, arm, kind, blob, "S T D apply independently", flush=True)
    stage.instrument(tree, arm, "public" if kind == "bare" else "audit")
    if kind == "bare":
        test_reader(tree)


def setup(root):
    """Share only fixtures and references with the original scratch tree."""
    here = root / "transfer"
    for d in ["guards", "inputs"]:
        link = here / d
        if not link.exists():
            link.symlink_to(root / d, target_is_directory=True)
        if not link.samefile(root / d):
            raise ValueError(link)
    (here / "out").mkdir(exist_ok=True)
    return here


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("root", type=Path)
    p.add_argument("phase", choices=["stage", "build", "check"])
    p.add_argument("--kinds", nargs="+", choices=["bare", "audit"], default=["bare", "audit"])
    p.add_argument("--layouts", nargs="+", choices=local.LAYOUTS, default=local.LAYOUTS)
    p.add_argument("--arms", nargs="+", choices=local.ARMS, default=local.ARMS)
    a = p.parse_args()
    root = setup(a.root.resolve())
    for kind in a.kinds:
        for arm in a.arms:
            tree = root / "build" / f"{kind}-{arm}"
            if a.phase == "stage":
                install(tree, arm, kind)
            elif a.phase == "check":
                sp.run(
                    [
                        "cargo",
                        "check",
                        "--offline",
                        "--locked",
                        "--release",
                        "--tests",
                        "--example",
                        "handoff",
                        "-j",
                        "1",
                        "--target-dir",
                        "target-check",
                    ],
                    cwd=tree,
                    env=local.rust("default"),
                    check=True,
                )
            else:
                for layout in a.layouts:
                    print("build", kind, layout, arm, flush=True)
                    local.build(tree, layout, kind, root / "out" / f"{kind}-build-{layout}-{arm}")
