"""Build the film's browser player.

    python3 player/build.py              # player/out/: index.html and its parts, to serve over HTTP
    python3 player/build.py --one-file   # and player/out/first-return.html, which opens from a disk

Needs, once:

    rustup target add wasm32-unknown-unknown
    cargo install wasm-bindgen-cli --version 0.2.130 --locked
    npm install -g binaryen              # optional: wasm-opt, for a module about a third smaller
"""

import argparse
import base64
import os
import re
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "out"
NAME = "mibz2_film_player"


def run(*command, **more):
    return subprocess.run([str(c) for c in command], check=True, **more)


def build():
    target = Path(os.environ.get("CARGO_TARGET_DIR", HERE / "target"))
    shutil.rmtree(OUT, ignore_errors=True)
    shutil.copytree(HERE / "web", OUT)
    run("cargo", "build", "--release", "--lib", "--target", "wasm32-unknown-unknown", cwd=HERE)
    run(os.environ.get("WASM_BINDGEN", "wasm-bindgen"), "--target", "web", "--no-typescript", "--out-dir", OUT / "pkg",
        target / "wasm32-unknown-unknown" / "release" / f"{NAME}.wasm")
    glue = OUT / "pkg" / f"{NAME}.js"
    glue.write_text(re.sub(r"""from ['"]@fframes/editor['"]""", 'from "../host.js"', glue.read_text()))
    module = OUT / "pkg" / f"{NAME}_bg.wasm"
    opt = os.environ.get("WASM_OPT", "wasm-opt").split()
    if shutil.which(opt[0]):
        # It reads which features the module uses; with --all-features the result does not start in Chromium
        run(*opt, "-Oz", module, "-o", module)
    words = run("cargo", "run", "--quiet", "--release", "--bin", "words", "json", cwd=HERE.parent, capture_output=True, text=True,
                env={**os.environ, **({"CARGO_TARGET_DIR": os.environ["FILM_TARGET_DIR"]} if "FILM_TARGET_DIR" in os.environ else {})})
    (OUT / "words.js").write_text(f"export default {words.stdout.strip()};\n")


def one_file():
    """Everything in one page: its scripts as one module, the WebAssembly as text."""
    glue = (OUT / "pkg" / f"{NAME}.js").read_text()
    host = (OUT / "host.js").read_text().replace("export async", "async")
    words = (OUT / "words.js").read_text().replace("export default", "const words =")
    player = (OUT / "player.js").read_text()
    glue = re.sub(r"import \{ load_audio_wasm_callback \} from [^\n]*\n", "", glue)
    glue = re.sub(r"^export (?=class|function|async function)", "", glue, flags=re.M)
    glue = re.sub(r"^export \{([^}]*)\};?\s*$", lambda m: names(m[1]), glue, flags=re.M)
    player = re.sub(r"^import [^\n]*\n", "", player, flags=re.M)
    data = base64.b64encode((OUT / "pkg" / f"{NAME}_bg.wasm").read_bytes()).decode()
    unpack = (f'globalThis.filmModule = async () => Uint8Array.from(atob(document.getElementById("module").textContent), c => c.charCodeAt(0));\n')
    # The generated loader names its own address even when it is given the module
    glue = glue.replace("import.meta.url", "document.baseURI")
    code = "\n".join([unpack, host, words, glue, player])
    assert "</script" not in code
    page = (OUT / "index.html").read_text()
    old = '<script type="module" src="player.js"></script>'
    assert old in page
    page = page.replace(old, f'<script type="text/plain" id="module">{data}</script>\n<script type="module">\n{code}</script>')
    (OUT / "first-return.html").write_text(page)


def names(exports):
    """`export { a as b }` as constants, where the page uses another name than the glue."""
    lines = []
    for e in filter(None, (x.strip() for x in exports.split(","))):
        a, _, b = e.partition(" as ")
        if b == "default":
            b = "init"
        if b and a != b:
            lines.append(f"const {b} = {a};")
    return "\n".join(lines)


if __name__ == "__main__":
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--one-file", action="store_true")
    given = ask.parse_args()
    build()
    if given.one_file:
        one_file()
    for f in sorted(p for p in OUT.rglob("*") if p.is_file()):
        print(f"{f.stat().st_size:>10,}  {f.relative_to(OUT)}")
