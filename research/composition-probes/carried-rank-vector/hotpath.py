"""hotpath.py BIN C M T: one arm's straight hot path (near list move, next literal in the same word, a
packet that fits its chunk) from its disassembly, as llvm-mca input on stdout."""
import re, subprocess, sys

b, c, m, t = sys.argv[1:]
sym = f"mibz2::runs::ranks::front_x::<{c}, {m}, {t}>"
d = subprocess.run(["objdump", "-d", "--no-show-raw-insn", "-M", "intel", "-C", b], capture_output=True, text=True).stdout
body = d[d.index(f"<{sym}>:\n"):].split("\n\n")[0].splitlines()[1:]
ins = []
for l in body:
    x = re.match(r"\s*([0-9a-f]+):\t(.*)", l)
    if x:
        ins.append((int(x[1], 16), re.sub(r"\s*(#|<).*", "", x[2]).strip()))
at = {a: i for i, (a, _) in enumerate(ins)}
start = next(i for i, (_, t) in enumerate(ins) if re.match(r"cmp\s+\w+,0x21$", t))
out, i, seen = [], start, {}
while i not in seen:
    seen[i] = len(out)
    t = ins[i][1]
    op = t.split()[0]
    to = at.get(int(t.split()[1], 16)) if op.startswith("j") else None
    if op == "jmp":
        out.append("jmp .Lt")
        i = to
    elif op == "jbe" or op == "jb" and re.match(r"cmp\s+\w+,0x(11|21)$", ins[i - 1][1]):  # it fits; thin, or near
        out.append(op + " .Lt")
        i = to
    elif op.startswith("j"):
        out.append(op + " .Lt")
        i += 1
    else:
        if "nop" not in t and not t.startswith("data16"):
            out.append(re.sub(r"\[rip\+0x[0-9a-f]+\]", "[rip+0x40]", t))
        i += 1
    assert len(out) < 200, "lost the loop"
out = out[seen[i]:]  # the loop may be entered through a copy of its head
print(".intel_syntax noprefix\n.Lt:\n" + "\n".join(out))
