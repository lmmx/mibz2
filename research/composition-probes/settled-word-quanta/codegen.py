"""Compare the *unobserved* release paths, excluding relocated operands."""
from collections import Counter
import json
import os
import re

from lab import BASE, CARGO_FILES, FLAGS, HOME, OLD, RUST, digest, read, run, unpack

DRIVER = """#![forbid(unsafe_code)]
fn main() {
    let data = std::fs::read(std::env::args_os().nth(1).unwrap()).unwrap();
    let out = mibz2::decode_parallel(&data, 10).unwrap();
    println!("{}", std::hint::black_box(&out).len());
}
"""
WANTED = ("spell_inline_long_avx2", "Program::emit", "crc::clmul_update")


def compile_driver(src, layout):
    exe = "sq_driver"
    (src / "src/bin").mkdir(exist_ok=True)
    (src / f"src/bin/{exe}.rs").write_text(DRIVER)
    if "commit-hash: " + RUST not in read("rustc", "-Vv", cwd=src):
        raise RuntimeError("wrong toolchain")
    out = src / ("target-" + layout)
    env = dict(os.environ, RUSTFLAGS=FLAGS[layout], CARGO_TARGET_DIR=str(out))
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    run("cargo", "build", "--locked", "--release", "--offline", "--bin", exe, cwd=src, env=env)
    return out / "release" / exe


def functions(binary):
    listing = read("objdump", "-dC", "--no-show-raw-insn", "-Mintel", binary)
    chunks = re.split(r"^([0-9a-f]+) <(.+?)>:\n", listing, flags=re.M)
    return {name: (int(pos, 16), body.rstrip()) for pos, name, body in
            zip(chunks[1::3], chunks[2::3], chunks[3::3])}


def extract(binary, out, names=WANTED):
    listing = functions(binary)
    results = {}
    for short in names:
        hits = [(key, pos, body) for key, (pos, body) in listing.items()
                if key.replace(">::", "::").endswith(short)]
        if len(hits) != 1:
            names = [key for key in listing if "spell_" in key or "clmul_update" in key]
            raise ValueError((short, [x[0] for x in hits], names))
        key, pos, body = hits[0]
        (out / (short.replace("::", "_") + ".asm")).write_text(
            f"{pos:x} <{key}>:\n{body}\n")
        ops = []
        for line in body.splitlines():
            m = re.match(r"\s*([0-9a-f]+):\s+(.*)$", line)
            if not m:
                continue
            code = m[2].split("#")[0].strip()
            code = re.sub(r"\[rip[+-]0x[0-9a-f]+\]", "[rip+disp]", code)
            code = re.sub(r"\b[0-9a-f]+ <([^>]+)>", r"<\1>", code)
            ops.append(" ".join(code.split()))
        freq = Counter(op.split()[0] for op in ops)
        results[short] = {
            "address_mod64": pos % 64, "instructions": len(ops),
            "pclmul": sum(v for k, v in freq.items() if "pclmul" in k),
            "ymm": sum("ymm" in op for op in ops),
            "jcc": sum(v for k, v in freq.items() if k.startswith("j") and k != "jmp"),
            "normalized": ops,
        }
    return results


def main():
    report = {"rustc": RUST, "flags": FLAGS, "arms": {}}
    for tag, base in (("release35", OLD), ("control", BASE)):
        src = HOME / f"code-{tag}"
        unpack(src, base, *CARGO_FILES)
        for layout in FLAGS:
            name = tag + "-" + layout
            out = HOME / name
            out.mkdir(exist_ok=True)
            exe = compile_driver(src, layout)
            hot = extract(exe, out)
            assert hot["spell_inline_long_avx2"]["ymm"] and hot["crc::clmul_update"]["pclmul"]
            report["arms"][name] = dict(pin=base, sha256=digest(exe), hot=hot)
    for layout in FLAGS:
        baseline = report["arms"]["release35-" + layout]["hot"]
        current = report["arms"]["control-" + layout]["hot"]
        for key, now in current.items():
            old = baseline[key]
            now["same_normalized"] = now["normalized"] == old["normalized"]
    for r in report["arms"].values():
        for body in r["hot"].values():
            del body["normalized"]
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
