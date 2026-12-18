"""Stage ONLY committed files under target/, including the instrumented ab child."""
from pathlib import Path
import os
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = HERE.relative_to(ROOT)
INPUTS = (
    "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md",
    "src", "examples", "tests", "benches", "research/composition-probes/cycle-tape-emitter-i9/src",
)
SWITCH = """
    if matches!(arm, "whole" | "local") {
        let path = std::env::var_os("CHECKPOINT_HINTS").unwrap();
        mibz2::page_cursor::load(std::path::Path::new(&path));
    }
    mibz2::page_cursor::configure(arm);
"""


def stage(dest, stock):
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError("stage inside target/")
    dest.mkdir(parents=True)
    archive = subprocess.check_output(["git", "archive", "HEAD", *INPUTS, PROBE], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", dest], check=True, input=archive)
    probe = dest / PROBE
    if not stock:
        subprocess.run(["git", "apply", str(probe / "instrument.patch")], cwd=dest,
                       check=True, env={"PATH": os.environ["PATH"],
                                        "GIT_CEILING_DIRECTORIES": str(dest.parent)})
        for src, dst in [
            ("cursor.rs", "src/page_cursor.rs"),
            ("live.rs", "src/open/page_speller.rs"),
            ("tests.rs", "src/page_cursor/tests.rs"),
            ("grant.rs", "examples/grant.rs"),
        ]:
            (dest / dst).parent.mkdir(exist_ok=True)
            shutil.copyfile(probe / src, dest / dst)
    driver = (probe / "driver.rs").read_text().replace("// SWITCH",
                    'assert_eq!(arm, "stock");' if stock else SWITCH)
    ab = dest / "examples/ab.rs"
    needle = '        "mibz2" if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),'
    arms = '"stock"' if stock else '"base" | "whole" | "local" | "earn"'
    dispatch = f"        {arms} => checkpoint_run(arm, threads, path, h, last),\n"
    source = ab.read_text()
    if source.count(needle) != 1 or "fn checkpoint_run" in source:
        raise ValueError("unexpected ab child")
    ab.write_text(source.replace(needle, dispatch + needle) + "\n" + driver)


if __name__ == "__main__":
    stage(Path(sys.argv[1]), sys.argv[2] == "stock")
