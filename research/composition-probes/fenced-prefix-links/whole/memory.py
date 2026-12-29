"""Measure separate high-water marks of fresh Linux processes, in KiB."""

from pathlib import Path
import subprocess
import sys

from cases import SUITE


def measure(directory):
    """Use the exact uninstrumented rlibs and keep both input and result live."""
    subprocess.run(
        [
            "rustc",
            "+1.99.1",
            "-O",
            "-C",
            "target-cpu=skylake",
            "--edition=2021",
            Path(__file__).parent / "memory.rs",
            "--extern",
            f"stock={directory / 'libstock.rlib'}",
            "--extern",
            f"trial={directory / 'libtrial.rlib'}",
            "-o",
            directory / "memory",
        ],
        check=True,
    )
    print("corpus round arm requested active input output hwm rss vmpeak")
    for name, file in SUITE.items():
        for i in range(3):
            k = "1" if name == "wikidata" else "4"
            for j in range(2):
                arm = ["stock", "trial"][(i + j) % 2]
                r = subprocess.check_output(
                    ["taskset", "-c", "0-3", directory / "memory", file, arm, k], text=True
                )
                print(name, i, r.strip(), flush=True)


if __name__ == "__main__":
    measure(Path(sys.argv[1]).resolve())
