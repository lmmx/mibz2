"""Compile the pinned source in target/, adding a read-only Program probe."""
from pathlib import Path
import shutil
import subprocess
import tomllib

probe = Path(__file__).resolve().parent
base = Path("target/long-phase-fold")
base.mkdir(exist_ok=True)
src = base / "src"
shutil.copytree("src", src, dirs_exist_ok=True)


def append(path, body):
    with path.open("a") as f:
        print("\n" + body, file=f)


# Take the existing test-only constructor for the same CAP-split records.
runs = src / "runs.rs"
raw = runs.read_text()
method = raw.split("    pub(crate) fn of_column", 1)[1].split("    /// The records,", 1)[0]
append(runs, "impl Runs { pub(crate) fn of_column" + method.replace(
    "r.per[c as usize] += 1;", "") + "}")
crc = src / "crc.rs"
crc.write_text(crc.read_text().replace("const fn xpow_mod(", "pub(crate) const fn xpow_mod("))
append(src / "lib.rs", "fn main() { open::Program::probe(); }")
append(src / "open/out_tail_tour/program.rs", (probe / "probe.rs").read_text())

features = tomllib.loads(Path("Cargo.toml").read_text())["features"]
wanted = {"default"}
while not all(set(features[k]) <= wanted for k in wanted):
    wanted.update({f for k in wanted for f in features[k]})
args = [arg for k in sorted(wanted) for arg in ("--cfg", f'feature="{k}"')]
subprocess.run(["rustc", "--edition=2021", "-O", "-C", "overflow-checks=yes",
                *args, str(src / "lib.rs"), "-o", str(base / "probe")], check=True)
