"""Replay the alternate allocation only in a disposable release export."""
import shutil
import subprocess
import sys
from pathlib import Path

from stage import HERE, ROOT, insert


def change(path):
    assert path.resolve() != ROOT
    op = path / "src/open.rs"
    tour = path / "src/open/out_tail_tour.rs"
    parent = tour.with_suffix("")
    assert parent.is_dir() and not (parent / "overlay.rs").exists()
    shutil.copyfile(HERE / "overlay.rs", parent / "overlay.rs")
    with tour.open("a") as f:
        f.write("""
#[cfg(all(feature = "settled-ranks", feature = "spell-inline-long", target_arch = "x86_64"))]
mod overlay;
""")
    insert(op, "        let n = r.n;", """        #[cfg(feature = "spell-inline-long")]
        if settle && self.can_overlay(r) {
            return self.run_overlay(r, queues, rle_runs, k, take);
        }""", start="fn run_ranks(")
    cargo = path / "Cargo.toml"
    s = cargo.read_text()
    assert s.count("[dependencies]\n") == 1
    cargo.write_text(s.replace("[dependencies]\n", '[dependencies]\nbytemuck = "=1.25.2"\n'))
    lock = path / "Cargo.lock"
    s = lock.read_text()
    assert 'name = "bytemuck"\nversion = "1.25.2"' in s
    where = s.index(' "bzip2",', s.index('name = "mibz2"'))
    lock.write_text(s[:where] + ' "bytemuck",\n' + s[where:])
    subprocess.run(["rustfmt", "--edition=2021", "--config", "skip_children=true",
                    op, tour], cwd=path, check=True)


if __name__ == "__main__":
    change(Path(sys.argv[1]))
