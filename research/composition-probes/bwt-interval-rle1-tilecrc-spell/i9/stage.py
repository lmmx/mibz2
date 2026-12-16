"""Stage ONLY committed files under target/ for the isolated i9 ab children (`stock`, `fused`, `qbase`, `qearly`)."""
import importlib.util
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
PROBE_ROOT = HERE.parent
ROOT = PROBE_ROOT.parents[2]
PROBE_REL = PROBE_ROOT.relative_to(ROOT)
DS_PROBE_REL = Path("research/composition-probes/direct-spell-fused-clmul-settlement")
# Pinned released 0.5.31 direct-placement baseline (roles.baseline; src/ tree e5899f22...):
# staging INPUTS from BASELINE keeps stock/fused/qbase/qearly bit-exact and keeps
# validate-bench-deferred-interval-tour-i9 green on post-#3577 master.
BASELINE = "a264d6e965dd982982eafc67d75472ea60091b70"
SRC_TREE = "e5899f22d6c01ed581c0dabf81cb70fa24aa944d"
INPUTS = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
    "research/composition-probes/cycle-tape-emitter-i9/src",
)


def _ensure_baseline():
    if (
        subprocess.run(["git", "cat-file", "-e", f"{BASELINE}^{{commit}}"], cwd=ROOT).returncode
        != 0
    ):
        subprocess.run(
            ["git", "fetch", "--no-tags", "--depth=1", "origin", BASELINE],
            cwd=ROOT,
            check=True,
        )
    tree = subprocess.check_output(
        ["git", "rev-parse", f"{BASELINE}:src"], cwd=ROOT, text=True
    ).strip()
    if tree != SRC_TREE:
        raise ValueError(f"baseline {BASELINE[:12]} src tree {tree} != {SRC_TREE}")


def load_mod(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    obj = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(obj)
    return obj


def replace_once(text, old, new, label):
    cnt = text.count(old)
    assert cnt == 1, f"{label}: expected 1 match, found {cnt}"
    return text.replace(old, new, 1)


def change(p, old, new):
    p.write_text(replace_once(p.read_text(), old, new, str(p)))


def suffix(path, content):
    with path.open("a") as f:
        f.write("\n" + content + "\n")


def stage(dest, arm):
    assert arm in ("stock", "fused", "qbase", "qearly"), arm
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError("stage inside target/")
    dest.mkdir(parents=True)
    _ensure_baseline()
    base_archive = subprocess.check_output(["git", "archive", BASELINE, *INPUTS], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", dest], check=True, input=base_archive)
    extra = (DS_PROBE_REL,) if arm == "fused" else ()
    probe_archive = subprocess.check_output(
        ["git", "archive", "HEAD", PROBE_REL, *extra], cwd=ROOT
    )
    subprocess.run(["tar", "-x", "-C", dest], check=True, input=probe_archive)
    probe = dest / PROBE_REL
    src = dest / "src"

    config_arm = ""
    reset_witness = ""
    check_witness = ""
    if arm == "fused":
        ds_probe = dest / DS_PROBE_REL
        subprocess.run(
            ["git", "apply", str(ds_probe / "candidate.patch")],
            cwd=dest,
            check=True,
            env={
                "PATH": os.environ["PATH"],
                "GIT_CEILING_DIRECTORIES": str(dest.parent),
            },
        )
        shutil.copyfile(ds_probe / "tests.rs", src / "open/direct_spell_tests.rs")
        config_arm = 'mibz2::configure_direct_spell_arm("fused");'
    elif arm in ("qbase", "qearly"):
        prior = load_mod(probe / "build.py")
        prior.PROBE_DIR = probe
        prior.REPO_ROOT = dest
        orig_lib = (src / "lib.rs").read_text()
        prior.apply_overlay(dest)
        (src / "lib.rs").write_text(orig_lib)
        # Lightweight 1-atomic-per-block witness (932 increments across 838.8 MB) to prove
        # the deferred direct-placement path is genuinely active on Wikidata x4 (never a no-op).
        suffix(
            src / "lib.rs",
            """#[doc(hidden)]
pub static DIT_WITNESS_PROGRAMS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[doc(hidden)]
pub static DIT_WITNESS_EARLY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[doc(hidden)]
pub fn dit_placement_active() -> bool {
    crate::parallel::pool_workers_here(10, crate::Kernels::detect()).is_some()
}
""",
        )
        if arm == "qbase":
            lower = load_mod(probe / "placement/lower.py")
            lower.HERE = probe / "placement"
            lower.apply(src, "Q", change, suffix)
            change(
                src / "open/out_tail_tour/program.rs",
                "        self.len = end;",
                "        self.len = end;\n        crate::DIT_WITNESS_PROGRAMS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);",
            )
            reset_witness = "mibz2::DIT_WITNESS_PROGRAMS.store(0, std::sync::atomic::Ordering::Relaxed);"
            check_witness = (
                "let n_prog = mibz2::DIT_WITNESS_PROGRAMS.load(std::sync::atomic::Ordering::Relaxed);\n"
                '    eprintln!("deferred-tour qbase witness programs={n_prog}");\n'
                "    if mibz2::dit_placement_active() {\n"
                '        assert_eq!(n_prog, 932, "qbase must accept all 932 large Wikidata x4 blocks");\n'
                "    }"
            )
        else:
            lower = load_mod(probe / "followup/lower.py")
            lower.HERE = probe / "followup"
            lower.apply(src, "Q3", change, suffix)
            change(
                src / "open/out_tail_tour/program.rs",
                "        self.len = prep.edited_len;",
                "        self.len = prep.edited_len;\n        crate::DIT_WITNESS_PROGRAMS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);",
            )
            change(
                src / "open/out_tail_tour/program.rs",
                "            prep.edited_len,\n            work,\n            dst,\n            k,\n        )",
                "            prep.edited_len,\n            work,\n            dst,\n            k,\n        );\n        let _ = (crate::DIT_WITNESS_PROGRAMS.fetch_add(1, std::sync::atomic::Ordering::Relaxed), crate::DIT_WITNESS_EARLY.fetch_add(1, std::sync::atomic::Ordering::Relaxed));\n        return emit_res;",
            )
            # Cleanly bind emit_res before returning
            change(
                src / "open/out_tail_tour/program.rs",
                "        emit_direct(\n            &o.inline16,\n            &o.lens,\n            &o.spelling,\n            &self.arena.next_page,\n            &self.segments,\n            prep.edited_len,",
                "        let emit_res = emit_direct(\n            &o.inline16,\n            &o.lens,\n            &o.spelling,\n            &self.arena.next_page,\n            &self.segments,\n            prep.edited_len,",
            )
            reset_witness = (
                "mibz2::DIT_WITNESS_PROGRAMS.store(0, std::sync::atomic::Ordering::Relaxed);\n"
                "    mibz2::DIT_WITNESS_EARLY.store(0, std::sync::atomic::Ordering::Relaxed);"
            )
            check_witness = (
                "let n_prog = mibz2::DIT_WITNESS_PROGRAMS.load(std::sync::atomic::Ordering::Relaxed);\n"
                "    let n_early = mibz2::DIT_WITNESS_EARLY.load(std::sync::atomic::Ordering::Relaxed);\n"
                '    eprintln!("deferred-tour qearly witness programs={n_prog} early_pre_p1={n_early}");\n'
                "    if mibz2::dit_placement_active() {\n"
                '        assert_eq!(n_prog, 932, "qearly must accept all 932 large Wikidata x4 blocks");\n'
                '        assert!(n_early > 0, "qearly must exercise pre-Phase-1 early publication");\n'
                "    }"
            )

    driver = (
        f'const DIT_EXPECTED_ARM: &str = "{arm}";\n'
        + (probe / "i9/driver.rs")
        .read_text()
        .replace("// CONFIG_ARM", config_arm)
        .replace("// RESET_WITNESS", reset_witness)
        .replace("// CHECK_WITNESS", check_witness)
    )
    ab = dest / "examples/ab.rs"
    enum_needle = "enum Decoder {\n    Mibz2,"
    parse_needle = "            _ => match occ_arm(name) {"
    decode_needle = "        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),"
    cmd_needle = '        Some("child") => {\n'
    parse_arms = f'            "{arm}" => Decoder::DeferredTour("{arm}"),\n'
    source = ab.read_text()
    if (
        source.count(enum_needle) != 1
        or source.count(parse_needle) != 1
        or source.count(decode_needle) != 1
        or source.count(cmd_needle) != 1
        or "fn deferred_tour_run" in source
    ):
        raise ValueError("unexpected ab child")
    source = source.replace(enum_needle, "enum Decoder {\n    DeferredTour(&'static str),\n    Mibz2,", 1)
    source = source.replace(parse_needle, parse_arms + parse_needle, 1)
    source = source.replace(
        decode_needle,
        "        Decoder::DeferredTour(name) => deferred_tour_run(name, threads, path, h, last),\n"
        + decode_needle,
        1,
    )
    source = source.replace(
        cmd_needle,
        '        Some("check-deferred-tour-x4") => check_deferred_tour_x4(),\n' + cmd_needle,
        1,
    )
    ab.write_text(source + "\n" + driver)


if __name__ == "__main__":
    stage(Path(sys.argv[1]), sys.argv[2])
