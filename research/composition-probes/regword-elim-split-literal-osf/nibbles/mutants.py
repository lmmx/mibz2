"""Fault injection against actual AVX2 constructors and V4's direct writer, in target only."""
import shutil
import subprocess

from stage import OUT, P, replace

if __name__ == "__main__":
    base = OUT / "mutate"
    stages = [
        ("dual_page_v2", 0),
        ("packed_quantum_v3", 1),
        ("packed_quantum_v4", 3),
        ("packed_quantum_v4", 3),
    ]
    for i, (name, arm) in enumerate(stages):
        folder = base / str(i)
        (folder / "nibbles").mkdir(parents=True, exist_ok=True)
        shutil.copy(P / "audit.rs", folder / "nibbles/audit.rs")
        shutil.copytree(P.parent / "src", folder / "src", dirs_exist_ok=True)
        source = folder / "src" / (name + ".rs")
        text = source.read_text()
        if i == 3:
            old = "page_ptr.add(lit_base),\n                                        dst_ptr.add(d),\n                                        32,"
            text = replace(text, old, old.replace("32,", "0,"))
        else:
            text = replace(text, "as *mut __m256i, lits);", "as *mut __m256i, _mm256_setzero_si256());")
        source.write_text(text)
        subprocess.run(["rustc", "--edition=2021", "-Aunused", "nibbles/audit.rs",
                        "-o", "check"], cwd=folder, check=True)
        bad = subprocess.run(["./check"], cwd=folder, capture_output=True, encoding="utf8")
        assert bad.returncode == 101 and f"case 0 arm {arm}" in bad.stderr, bad
        print("zero-copy" if i == 3 else "zero-literals", name, "detected", f"case=0 arm={arm}", flush=True)
