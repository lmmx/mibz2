#!/usr/bin/env python3
"""Build a throwaway checkout. Never patch the working repository."""
from pathlib import Path
import argparse
import os
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = "935239c7f9eabd1a01b87fd8a29988d78bde0fb6"
INPUTS = {
    "Cargo.toml": "42c2658897f5cabab1caf1da2b0b10e8754b8c33",
    "Cargo.lock": "48200199f6dbdefd6ac50848fb9d34ea27512f70",
    "rust-toolchain.toml": "9ee8d3dc265028f3c048b0e8688e2032c3b06aa7",
    "src": "6306f2d4f49c56b540d44ba3941cb8d86e0243a3",
    "examples": "f183f85231dd184c19f67151360e8286931a7c99",
    "tests": "9fbd7d1a4fb47b19e2b6d6dc8fed0f07b723400d",
    "benches": "a22d2879f0cfe3f20918740caca569929a016947",
}


def once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"not a unique marker: {old!r}")
    return text.replace(old, new)


def instrument(w, arm, kind):
    if kind == "bare":
        return
    if kind == "public":
        shutil.copyfile(HERE / "public.rs", w / "examples" / "handoff.rs")
        return
    src = w / "src"
    path = src / "open.rs"
    code = path.read_text()
    start = code.index("    fn construct_ranks(")
    i = code.index("        stats.table_bytes = 4 * m as usize;\n", start)
    i = code.index("\n", i) + 1
    j = code.index("        Some((stats, r.mark, bits))", i)
    if kind == "profile":
        # A common out-of-line boundary solely to switch Callgrind collection.
        # Absolute cycles and elapsed times of this build are never compared.
        body = code[i:j].replace("&cursors,", "cursors,")
        wrapper = """
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn handoff_wire(
        &mut self,
        r: &crate::runs::ranks::Ranks,
        out: &[u8],
        heads: &outq::Heads,
        cursors: &[usize; 256],
        bits: u32,
        avx2: bool,
    ) {
        let _ = avx2;
""" + body + "    }\n"
        call = "        self.handoff_wire(r, out, heads, &cursors, bits, avx2);\n"
        code = code[:i] + call + code[j:]
        place = code.index("\n    }", i) + len("\n    }")
        code = code[:place] + "\n" + wrapper + code[place:]
        shutil.copyfile(HERE / "profile.rs", w / "examples" / "handoff.rs")
    else:
        assert kind == "audit"
        shutil.copyfile(HERE / "links_audit.rs", src / "open" / "links_audit.rs")
        call = """        links_audit::check(
            self, out, heads, &r.queues.spill, &cursors, bits, m as usize, OBSERVE,
        );
""".replace("OBSERVE", "recover_aa" if arm == "s" else "false")
        code = code[:j] + call + code[j:] + "\npub(crate) mod links_audit;\n"
        if arm == "s":
            sp = src / "open" / "sparse.rs"
            s = once(sp.read_text(), "    edges[at] & mask",
                     "    super::links_audit::read_key();\n    edges[at] & mask")
            s = once(s, "|b| target(edges, b.dst() as usize, mask) < lo",
                     "|b| { super::links_audit::probe(); target(edges, b.dst() as usize, mask) < lo }")
            sp.write_text(s)
        with (src / "placed" / "contiguous.rs").open("a") as f:
            f.write("\n" + (HERE / "blocks.rs").read_text())
        shutil.copyfile(HERE / "audit.rs", w / "examples" / "handoff.rs")
    path.write_text(code)


def stage(w, arm, kind, rev):
    pin = subprocess.check_output(["git", "rev-parse", "--verify", f"{rev}^{{commit}}"],
                                  cwd=ROOT, text=True).strip()
    ids = subprocess.check_output(["git", "rev-parse", *(f"{pin}:{k}" for k in INPUTS)],
                                  cwd=ROOT, text=True).splitlines()
    if ids != list(INPUTS.values()):
        raise ValueError(f"input tree differs at {pin}: {ids}")
    w.mkdir(parents=True, exist_ok=False)
    archive = subprocess.check_output(["git", "archive", pin, *INPUTS, "README.md"], cwd=ROOT)
    subprocess.run(["tar", "-xf", "-"], input=archive, cwd=w, check=True)
    if arm == "s":
        # Only git is guaranteed in the workstation image. Confine patch
        # discovery to the staged tree, even under the checkout's target/.
        env = {**os.environ, "GIT_CEILING_DIRECTORIES": str(w.resolve().parent)}
        subprocess.run(["git", "apply", "--no-index", str(HERE / "s.patch")],
                       check=True, cwd=w, env=env)
        actual = subprocess.check_output(["git", "hash-object", "src/open.rs"], cwd=w,
                                         text=True, env=env).strip()
        if actual != "5e114f5f797d5db5ef525f11dceb76d3ecf96e53":
            raise ValueError(f"wrong overlay result: {actual}")
        shutil.copyfile(HERE / "sparse.rs", w / "src" / "open" / "sparse.rs")
    instrument(w, arm, kind)
    print(pin, arm, kind, w)


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("target", type=Path)
    cli.add_argument("arm", choices=["base", "s"])
    cli.add_argument("kind", choices=["bare", "public", "profile", "audit"])
    cli.add_argument("--ref", default=BASE, help="HEAD also works in a shallow clone at equal trees")
    args = cli.parse_args()
    stage(args.target.resolve(), args.arm, args.kind, args.ref)
