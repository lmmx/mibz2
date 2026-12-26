"""Does the checker see an error? Each mutant is the kernel with one change, built apart and run on made blocks and on two cargo blocks.

usage: python3 mutants.py [FIRST [LAST]]    from anywhere; builds in target/cfe-windows/mutant. Every line should say `caught`.
"""
import pathlib
import shutil
import subprocess
import sys

here = pathlib.Path(__file__).resolve().parent
root = here.parents[3]
to = root / "target/cfe-windows/mutant"
MUTANTS = [
    ("one class of ranks up to 208 bytes", "if la <= 192 {", "if la <= 208 {"),
    ("rank 62 in the wrong class", "_mm256_cmpgt_epi8(_mm256_set1_epi8(-64), x)", "_mm256_cmpgt_epi8(_mm256_set1_epi8(-66), x)"),
    ("a move inside an eight left out", "        step!(8 * i + 6, 7);\n", ""),
    ("pairs of eights in the wrong order", "for u in (0..i).rev() {\n            // SAFETY", "for u in 0..i {\n            // SAFETY"),
    ("rows over 127 not counted", "            self.over[usize::from(r[i] >> 8)] += rows - CAP;\n", ""),
    ("no ninth bit for a place of rank 62", "(_mm256_set1_epi8(1), _mm256_set1_epi8(63))", "(_mm256_set1_epi8(1), _mm256_set1_epi8(61))"),
    ("marks not cleared in time", "self.stamp + LANES as u32 > 255", "self.stamp + LANES as u32 > 287"),
    ("the list's odd 32 not packed", '"jz 6f",', '"jmp 6f",'),
    ("a long run at a batch's first literal lost", "if i as usize >= BATCH {\n            (*to)", "if i as usize > BATCH {\n            (*to)"),
    ("no stop at a long run", '            "jb 7f",\n            "cmp {i}', '            "cmp {i}'),
    ("a run of seven symbols not long", "longs += usize::from(k > 6);", "longs += usize::from(k > 7);"),
    ("symbols after the block's end", "e[left..].fill(2);", "e[left..].fill(0);"),
    ("symbol 256 taken for 255", "(*b).s[self.place(b, p / 32) + k as usize] = 0;", "(*b).s[self.place(b, p / 32) + k as usize] = 255;"),
    ("a long run at the last literal", "if ((*(*turn).long).0 as usize) < end {", "if ((*(*turn).long).0 as usize) < end - W + 1 {"),
    ("symbols past the list not noticed", "_mm256_set1_epi8(la.min(255) as u8 as i8)", "_mm256_set1_epi8(-1)"),
    ("the first run left out of the list", "(*st).x[0][la - 1] += open << 8;", "(*st).x[0][la - 1] += (open - 1) << 8;"),
    ("a window's widths in the order of the literals", "s[k % 16 / 4][k / 16 * 16", "s[k % 16 / 4 ^ 1][k / 16 * 16"),
]
first = int(sys.argv[1]) if len(sys.argv) > 1 else 0
last = int(sys.argv[2]) if len(sys.argv) > 2 else len(MUTANTS)
shutil.copytree(here, to, dirs_exist_ok=True)
toml = (here / "Cargo.toml").read_text().replace("../../../../target/cfe-windows/head", str(root / "target/cfe-windows/head"))
(to / "Cargo.toml").write_text(toml)
source = (here / "src/front.rs").read_text()
for i, (name, a, b) in list(enumerate(MUTANTS))[first:last]:
    assert source.count(a) == 1, (name, source.count(a))
    (to / "src/front.rs").write_text(source.replace(a, b))
    env = {**__import__("os").environ, "CARGO_TARGET_DIR": str(root / "target/cfe-windows/build-mutant")}
    subprocess.run(["cargo", "build", "-j", "2", "--release", "-q"], cwd=to, env=env, check=True, stderr=subprocess.DEVNULL)
    bin = root / "target/cfe-windows/build-mutant/release"
    made = subprocess.run([str(bin / "made"), "1280", "5"], capture_output=True, text=True)
    file = subprocess.run([str(bin / "check"), str(root / "corpora/other/cargo.bz2"), str(root / "target/cfe/cargo.blocks"), "30"], capture_output=True, text=True)
    said = next((l for l in made.stderr.splitlines() if l.startswith("case")), "")[:90]
    print(f"{i:2} {name}: {'caught' if made.returncode or file.returncode else 'NOT CAUGHT'} (made {made.returncode}, cargo {file.returncode}) {said}", flush=True)
