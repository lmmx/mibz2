#!/usr/bin/env python3
"""Seed the same defect in the Blood and the safe-Rust owned-tail kernels, one language at a
time, and report who finds it: the compiler, the verifier, or nobody.

    python3 mutants.py CAPTURE [blood|rust]      (after run.sh build; works in a temporary copy)
"""
import os, pathlib, re, shutil, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
BLOOD = pathlib.Path(os.environ.get("BLOOD", HERE / "work/toolchain/blood")).resolve()
B, R = "blood/owned.blood", "rust/src/owned.rs"

# name: {language: (old, new)}; the first occurrence is replaced
MUTANTS = {
    "none (must pass)": {"blood": ("", ""), "rust": ("", "")},
    "forget to put the bottom tail back": {
        "blood": ("    restore(mut a, BOT, move y)\n", ""),
        "rust": ("    restore(a, 1, y);\n", "")},
    "overwrite a held tail that was never placed": {
        "blood": ("                place_after(mut a, BOT, move y, x.id)\n", ""),
        "rust": ("                place(a, 1, y, x.id, next);\n", "")},
    "put the top tail back twice": {
        "blood": ("    restore(mut a, TOP, move x)\n", "    restore(mut a, TOP, move x)\n" * 2),
        "rust": ("    restore(a, 0, x);\n", "    restore(a, 0, x);\n" * 2)},
    "read a tail after placing it": {
        "blood": ("                place_after(mut a, TOP, move x, y.id)\n                x = take(a, TOP, px)",
                  "                place_after(mut a, TOP, move x, y.id)\n                x = take(a, TOP, x.prev)"),
        "rust": ("                place(a, 0, x, y.id, next);\n                x = take(a, 0, px);",
                 "                place(a, 0, x, y.id, next);\n                x = take(a, 0, x.prev);")},
    "leave a held width and word stale in the arena": {
        "blood": ("                a[x.id.to_u64()].width = x.width\n                a[x.id.to_u64()].word = word\n", ""),
        "rust": ("                (n.width, n.word) = (x.width, word);\n", "                let _ = n;\n")},
    "place the top tail in the bottom order": {
        "blood": ("place_after(mut a, TOP, move x, y.id)", "place_after(mut a, BOT, move x, y.id)"),
        "rust": ("place(a, 0, x, y.id, next)", "place(a, 1, x, y.id, next)")},
    "join the words the wrong way round": {
        "blood": ("join(mut tape, x.word, y.word)", "join(mut tape, y.word, x.word)"),
        "rust": ("(x.word, y.word);", "(y.word, x.word);")},
}

HUNG = -99  # a broken list can be a cycle

def run(cmd, cwd, **env):
    try:
        return subprocess.run(cmd, cwd=cwd, env={**os.environ, **env}, capture_output=True, text=True, timeout=60)
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(cmd, HUNG, "", "")

def first_error(r):
    lines = (r.stdout + r.stderr).splitlines()
    return next((l.strip() for l in lines if re.search(r"rejected|error\[", l)), lines[0] if lines else "?")[:130]

def main():
    capture = pathlib.Path(sys.argv[1]).resolve()
    for lang in sys.argv[2:] or ["blood", "rust"]:
        with tempfile.TemporaryDirectory(dir=os.environ.get("TMPDIR")) as d:
            d = pathlib.Path(d)
            for sub in ("blood", "rust"):
                shutil.copytree(HERE / sub, d / sub, ignore=shutil.ignore_patterns("target", ".blood"))
            shutil.copytree(HERE / "work", d / "work", symlinks=True)
            env = {"CARGO_TARGET_DIR": str(d / "target")}
            file = d / (B if lang == "blood" else R)
            clean = file.read_text()
            for name, edits in MUTANTS.items():
                old, new = edits[lang]
                assert clean.count(old) >= 1, (lang, name)
                file.write_text(clean.replace(old, new, 1))
                if lang == "blood":
                    r = run([BLOOD, "check"], d / "blood")
                    if r.returncode == 0:
                        r = run([BLOOD, "build", "induct", "--emit", "staticlib", "-o", d / "work/libinduct.a"], d / "blood")
                        assert r.returncode == 0, r.stderr
                if r_ok(lang, d, env) if lang == "rust" else r.returncode == 0:
                    b = run(["cargo", "build", "--release"], d / "rust", **env)
                    assert b.returncode == 0, b.stderr
                    warn = " (with a warning)" if "warning: " in b.stderr else ""
                    exe = d / "target/release/blood-induction"
                    codes = [(n, run([exe, n, *a], d).returncode) for n, a in (("verify", [capture]), ("fuzz", ["2000"]))]
                    found = [n + " (it never ends)" * (c == HUNG) for n, c in codes if c]
                    verdict = f"compiles{warn}; " + ("found by " + ", ".join(found) if found else "NOT FOUND")
                else:
                    if lang == "rust":
                        r = LAST[0]
                    verdict = "rejected: " + first_error(r)
                print(f"{lang}\t{name}\t{verdict}", flush=True)

LAST = [None]
def r_ok(lang, d, env):
    LAST[0] = run(["cargo", "check", "--release"], d / "rust", **env)
    return LAST[0].returncode == 0

main()
