"""Isolate this pin's production decoder plus the direct placement experiment."""
import hashlib
import shutil
import subprocess as sp
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = HERE.relative_to(ROOT)
FILES = ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md",
         "src", "examples", "tests", "benches", "research/composition-probes/cycle-tape-emitter-i9/src")
SOURCE = ("budget.rs", "linear.rs", "zero.rs", "tests.rs", "x4.rs", "pressure.rs")
LINEAR_DIGEST = "628ec062586de83d2efe658157dcd08768bc4ae801cc69582ead11283558e31a"
ROUTE = """        Decoder::Budget => whole(path, h, last, |d| {
            let (out, width) = mibz2::placed::contiguous::budget::guarded(d, threads)
                .map_err(|e| e.to_string())?;
            // Only check the observed route after the API has returned.
            let expected = match (threads, std::path::Path::new(path).file_name()
                                             .and_then(|f| f.to_str())) {
                (4, _) => 0,
                (10 | 20, Some("wikidata.bz2" | "wikidata-x4.concat")) => 10,
                (10 | 20, Some("text.bz2" | "text-x8.bz2")) => 8,
                (10 | 20, Some("random.bz2")) => 3,
                _ => return Err("unregistered placement cell".to_owned()),
            };
            if width != expected {
                return Err(format!("placement width {width}, expected {expected}"));
            }
            Ok(out)
        }),
"""



def _pin():
    """The registered pin, fetched once if this checkout lacks it (a shallow CI clone)."""
    if sp.run(["git", "cat-file", "-e", f"{PIN}^{{commit}}"], cwd=ROOT).returncode:
        sp.run(["git", "fetch", "--no-tags", "--depth=1", "origin", PIN], cwd=ROOT, check=True)
    return PIN

def before(path, needle, insert):
    data = path.read_text()
    if data.count(needle) != 1:
        raise ValueError(f"expected one insertion point {needle!r} in {path}")
    path.write_text(data.replace(needle, insert + needle))


BASELINE = "15b5aaa03f39918cf88b4a2cc1d1e7ae68d8ca7b"
# The registered run's exact pin (its queue row, bench-prefix-budget-placement-i9). Everything staged from the
# checkout besides the baseline `src/` comes from it, not from the working tree: the run at
# the pin stages the same bytes as before, and a later `examples/ab.rs` (a dry run on a later
# master) can neither move the staging's insertion points nor reach for library API the
# baseline lacks.
PIN = "efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96"


def append(path, data):
    with path.open("a") as file:
        file.write("\n" + data + "\n")


def stage(dest):
    dest = dest.resolve()
    if (ROOT / "target").resolve() not in dest.parents:
        raise ValueError("choose a fresh directory in target/")
    dest.mkdir(parents=True)
    # The overlay is on the registered baseline's decoder source (the control, 15b5aaa0),
    # not on whatever master's src has since become: once the placement is ported into src
    # (0.5.31) staging it from HEAD would define its modules twice.
    others = [f for f in FILES if f != "src"]
    archive = sp.check_output(
        ["git", "archive", _pin(), *others, *(PROBE / name for name in SOURCE)], cwd=ROOT
    )
    sp.run(["tar", "-x", "-C", dest], check=True, input=archive)
    try:
        base = sp.check_output(["git", "archive", BASELINE, "src"], cwd=ROOT)
    except sp.CalledProcessError:
        # a shallow checkout (CI fetches two commits) has no such tree: fetch exactly it
        sp.run(["git", "fetch", "--no-tags", "--depth=1", "origin", BASELINE], cwd=ROOT, check=True)
        base = sp.check_output(["git", "archive", BASELINE, "src"], cwd=ROOT)
    sp.run(["tar", "-x", "-C", dest], check=True, input=base)
    src = dest / "src"
    probe = dest / PROBE
    if hashlib.sha256((probe / "linear.rs").read_bytes()).hexdigest() != LINEAR_DIGEST:
        raise ValueError("unexpected version of the linear planner")
    module = src / "placed/contiguous"
    (module / "budget").mkdir(parents=True)
    shutil.copyfile(probe / "linear.rs", module.with_suffix(".rs"))
    shutil.copyfile(probe / "budget.rs", module / "budget.rs")
    shutil.copyfile(probe / "tests.rs", module / "budget/pooled_budget_tests.rs")
    shutil.copyfile(probe / "zero.rs", src / "demand_zero.rs")
    append(src / "lib.rs", '#[cfg(feature = "pooled-division")]\nmod demand_zero;')
    append(src / "placed.rs", "#[doc(hidden)]\npub mod contiguous;")
    append(module.with_suffix(".rs"), "pub mod budget;")
    append(module / "budget.rs", "#[cfg(all(test, not(miri)))]\nmod pooled_budget_tests;")
    for helper in ("bzip2", "text"):
        before(src / "placed.rs", f"fn {helper}(", "pub(super) ")
    shutil.copyfile(probe / "pressure.rs", dest / "examples/placement_pressure.rs")
    ab = dest / "examples/ab.rs"
    # Both arms read the identical full input before the read mark.
    s = ab.read_text()
    old = ("    let data = std::fs::read(path).map_err(|e| e.to_string())?;\n"
           "    marks().read = Some(Instant::now());\n"
           "    let out = call(&data)?;\n"
           "    marks().api = Some(Instant::now());")
    assert s.count(old) == 1
    s = s.replace(old, """    let data = compressed_input(path)?;
    marks().read = Some(Instant::now());
    let out = call(&data)?;
    marks().api = Some(Instant::now());
    if is_repeat(path) && out.len() != X4_OUT {
        return Err("wrong x4 output length".to_string());
    }""")
    ab.write_text(s)
    append(ab, (probe / "x4.rs").read_text())
    before(ab, '        Some("child") => {\n', '        Some("check-placement-x4") => check_placement_x4(),\n')
    before(ab, "    WholeFirsttouch,\n", "    Budget,\n")
    before(ab, '            "mibz2-whole" => Decoder::Whole,',
           '            "budget" => Decoder::Budget,\n')
    before(ab, "        Decoder::Whole => whole(path, h, last, |d| {", ROUTE)


if __name__ == "__main__":
    stage(Path(sys.argv[1]))
