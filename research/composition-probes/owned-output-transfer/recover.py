"""Verify the recovered records at their original commits, optionally materializing copies."""

import argparse
import csv
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def recover(directory=None):
    """Check each Git object against the tracked index, without fetching or changing refs."""
    if directory is not None:
        directory = directory.resolve()
        if directory.is_relative_to(ROOT):
            raise ValueError("choose a new destination outside the checkout")
        directory.mkdir()
    count = 0
    with (HERE / "history.tsv").open() as f:
        for group, ref, commit, blob, path in list(csv.reader(f, delimiter="\t"))[1:]:
            key = commit + ":" + path
            if (
                Path(path).is_absolute()
                or ".." in Path(path).parts
                or "/" in group
                or group in (".", "..")
            ):
                raise ValueError(path)
            result = subprocess.run(
                ["git", "rev-parse", "--verify", key],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=False,
            )
            if result.returncode != 0:
                raise ValueError(f"missing {key}, fetch origin {ref} or the exact pin {commit}")
            if result.stdout.strip() != blob:
                raise ValueError("changed record " + path)
            if directory is not None:
                out = directory / group / path
                out.parent.mkdir(parents=True, exist_ok=True)
                with out.open("xb") as output:
                    subprocess.run(
                        ["git", "cat-file", "blob", blob], cwd=ROOT, stdout=output, check=True
                    )
            count += 1
    print(count, "pinned records verified")


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--extract", type=Path)
    recover(p.parse_args().extract)
