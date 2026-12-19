"""hotpath.py BIN SYMBOL: the straight-line hot path of a front arm (near move, next literal in
the same word, short run) from its objdump, as an llvm-mca input on stdout. Block 1 runs from
the literal's symbol load (the instruction before `cmp REG,0x21`) to the branch on `w`; block 2
from the `w != 0` side of that branch to the unconditional jump back."""
import re, subprocess, sys
bin_, sym = sys.argv[1], sys.argv[2]
d = subprocess.run(["objdump", "-d", "--no-show-raw-insn", "-M", "intel", "-C", bin_],
                   capture_output=True, text=True).stdout
lines, on = [], False
for l in d.splitlines():
    if l.endswith(f"<{sym}>:"):
        on = True; continue
    if on and not l.strip():
        break
    if on:
        m = re.match(r"\s*([0-9a-f]+):\t(.*)", l)
        if m:
            lines.append((int(m.group(1), 16), re.sub(r"\s*#.*$", "", m.group(2)).strip()))
addr = {a: i for i, (a, _) in enumerate(lines)}
i0 = next(i for i, (_, t) in enumerate(lines) if re.match(r"cmp\s+\w+,0x21$", t)) - 1
out, i = [], i0
while True:  # block 1
    t = lines[i][1]
    if re.match(r"test\s+(\w+),\1$", t) and lines[i + 1][1].startswith(("jne", "je ")):
        out.append(t); br = lines[i + 1][1]; break
    out.append(t); i += 1
tgt = int(br.split()[1], 16)
j = addr[tgt] if br.startswith("jne") else i + 2
while True:  # block 2
    t = lines[j][1]
    if t.startswith("jmp"):
        out.append("jmp .Lt"); break
    if t.startswith("nop") or "cs nop" in t:
        j += 1; continue
    out.append(re.sub(r"^(j[a-z]+)\s+[0-9a-f]+.*", r"\1 .Lt", t)); j += 1
out = [re.sub(r"^(j[a-z]+)\s+[0-9a-f]+.*", r"\1 .Lt", t) if t.startswith("j") else t for t in out]
print(".intel_syntax noprefix\n.Lt:\n" + "\n".join(out))
