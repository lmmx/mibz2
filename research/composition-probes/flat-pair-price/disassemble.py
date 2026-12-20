"""Check the *linked* hot paths before any scoring. GNU binutils + LTO IR."""
from collections import namedtuple
from hashlib import sha256
from pathlib import Path
import re
import subprocess
import sys

from forecast import ARMS

INS = namedtuple("Instruction", "addr raw text")
CPU = "x86-64"
FEATURES = "+avx,+avx2,+sse,+sse2,+sse3,+sse4.1,+sse4.2,+crc32,+ssse3"
PREFIX = "mibz2::open::endpoint::out_scratch_flat::"
PROBE = PREFIX + "pair_price::"


def require(value, reason):
    if not value:
        raise ValueError(reason)


def output(*args):
    return subprocess.check_output(args, text=True)


def symbols(binary):
    sym = {}
    for line in output("nm", "-nS", binary).splitlines():
        columns = line.split()
        if len(columns) == 4 and columns[2].lower() == "t":
            addr, size, _, label = columns
            sym[int(addr, 16)] = (label, int(size, 16))
    return sym


def attrs(path):
    # ISA permission cannot be recovered from opcodes that were not
    # selected. Join the *same link's* definitions to ELF by mangled name.
    text = path.read_text()
    groups = dict(re.findall(r"^attributes #(\d+) = (.*)$", text, re.M))
    result = {}
    for name, attr in re.findall(r"^define [^@\n]*@([^(\n]+)\(.*\) [^#\n]*#(\d+)", text, re.M):
        result[name] = (attr, dict(re.findall(r'"(target-cpu|target-features)"="([^"]+)"', groups[attr])))
    return result


def listing(binary, sym):
    body, names = {}, {}
    addr = -1
    for line in output("objdump", "-d", "-w", "-Mintel", "-C", binary).splitlines():
        m = re.match(r"^([0-9a-f]+) <(.+)>:$", line)
        if m:
            addr = int(m[1], 16)
            if addr in sym:
                names[m[2]] = addr
                body[addr] = []
            continue
        cols = line.split("\t")
        if addr in body and len(cols) == 3:
            pc = int(cols[0].strip().removesuffix(":"), 16)
            if pc < addr + sym[addr][1]:
                body[addr].append(INS(pc, bytes.fromhex(cols[1]), cols[2]))
    return names, body


def calls(code):
    return [i for i in code if re.match(r"(?:call|jmp)\s+[a-f0-9]+ <", i.text)]


def callee(ins):
    return int(ins.text.split()[1], 16)


def one(seq, reason):
    options = list(seq)
    require(len(options) == 1, (reason, options[:3]))
    return options[0]


def show(i):
    desc = i.text.replace(PROBE, "").replace(PREFIX, "")
    desc = desc.replace("mibz2::open::endpoint::Narrow", "Narrow")
    print(f"  {i.addr:06x}  {i.raw.hex(' '):26} {desc}")


def report(path, build):
    path = Path(path)
    release = path / build / "release"
    binary = release / "pair_price"
    ll = one((release / "deps").glob("pair_price-*.ll"), "use one clean build")
    flags = (path / (build + ".flags")).read_text().strip()
    expect = "-C target-cpu=x86-64 -C target-feature=+avx2"
    if build == "jcc32":
        expect += " -C llvm-args=-x86-branches-within-32B-boundaries"
    require(flags == expect, flags)
    print(build, flags)
    print("ELF SHA256", sha256(binary.read_bytes()).hexdigest())
    print("IR SHA256", sha256(ll.read_bytes()).hexdigest())
    print(output("objdump", "--version").splitlines()[0], "objdump -d -w -Mintel -C")
    print("LTO attributes required for every symbol below", CPU, FEATURES)
    sym, feature = symbols(binary), attrs(ll)
    names, body = listing(binary, sym)
    names_at = {v: k for k, v in names.items()}
    checked = set()
    crossings = 0

    def check(addr):
        nonlocal crossings
        if addr in checked:
            return
        checked.add(addr)
        name, (symbol, length) = names_at[addr], sym[addr]
        attr, isa = feature[symbol]
        require(isa == {"target-cpu": CPU, "target-features": FEATURES}, (name, isa))
        code = body[addr]
        data = b"".join(i.raw for i in code)
        require(len(data) == length, (name, length, len(data)))
        require(all("zmm" not in i.text and i.raw[0] != 0x62 for i in code), name)
        # Count conditional jumps that straddle or END at a 32B boundary.
        bad = sum(i.addr % 32 + len(i.raw) >= 32 for i in code
                  if re.match(r"j(?!mp)[a-z]+\s", i.text))
        crossings += bad
        print(f"{addr:06x} {length:5d} #{attr} jcc32={bad} {sha256(data).hexdigest()}",
              name.replace(PROBE, "").replace(PREFIX, ""))
        if build == "jcc32":
            require(bad == 0, (name, bad))

    def follow(code, label):
        i = one((i for i in calls(code) if names_at.get(callee(i), "").endswith(label)), label)
        show(i)
        check(callee(i))
        return body[callee(i)]

    arms = [names[PROBE + arm] for arm in ARMS]
    require(len(set(arms)) == 11, "merged treatment symbols")
    for arm, address in zip(ARMS, arms):
        print("\nArm", arm)
        check(address)
        code = body[address]
        width = 32 if arm.startswith(("H", "D1", "N1")) else 16
        dag = arm.startswith("N")
        pair = arm.startswith(("P", "H"))
        hill = width == 32 or dag
        if arm == "ship":
            code = follow(code, "induced_out_scratch_flat_with::<mibz2::open::endpoint::Narrow>")
            loop = follow(code, "::eliminate_narrow")
        else:
            loop = code
        if pair:
            # A length sum, not the max-operand cutoff used by N1 and N2.
            cut = int(arm[1:])
            j = one((j for j, i in enumerate(loop)
                     if re.match(r"cmp\s+\w+," + hex(cut) + "$", i.text)), arm)
            excerpt = loop[j-7:j+2]
            require(sum(i.text.startswith("shr") and i.text.endswith(",0x13")
                        for i in excerpt) == 2, arm)
            require(any(i.text.startswith(("lea", "add")) for i in excerpt), arm)
            for i in excerpt:
                show(i)
            discharge = follow(loop, f"::discharge::<{width}>")
            follow(discharge, f"::append::<{width}, 4>")
        else:
            limit = hex(((width+1) << 19)-1)
            lengths = [i for i in loop if i.text.startswith("cmp") and i.text.endswith(","+limit)]
            require(len(lengths) >= 2, (arm, limit))
            for i in lengths:
                show(i)
        if arm == "ship":
            follow(loop, "::put_cold")
        elif dag:
            follow(loop, "::push_dag")
            follow(code, "::seal_dag")
        else:
            follow(loop, f"::append::<{width}, 2>")
        # Only count the actual two-source copy, excluding the vectorized
        # initialization, epilogue and the 16-byte inline dictionary.
        reg = "ymm" if width == 32 else "xmm"
        moves = [(j, i) for j, i in enumerate(loop)
                 if re.match(r"vmov(?:[au]ps|dq[au])\s", i.text)
                 and reg in i.text and "rip" not in i.text]
        # The pinned worker spills its second XMM on this compiler.
        # Preserve that machine code. Demand register-only pair copies
        # on every matched safe control and treatment.
        all_moves = moves
        if arm == "ship":
            moves = [item for item in all_moves if "rsp" not in item[1].text]
        groups = []
        for k in range(len(moves)-3):
            group = moves[k:k+4]
            if group[-1][0]-group[0][0] > 40:
                continue
            reads = [i.text.split()[1].startswith(reg) for _, i in group]
            if reads == [True, True, False, False] and all("rsp" not in i.text for _, i in group):
                groups.append(group)
        cluster = one(groups, (arm, "expected two direct vector reads then two writes"))
        if arm == "ship":
            cluster = [item for item in all_moves if cluster[0][0] <= item[0] <= cluster[-1][0]]
        for _, i in cluster:
            require(i.raw[0] in (0xc4, 0xc5), (arm, "VEX required"))
            show(i)
        if pair:
            follow(code, f"::assign_pairs::<{width}>")
        else:
            follow(code, "::assign_bottom")
        if hill:
            follow(code, "::seal_long_flat")
        for tag, present in (("::push_dag", dag), ("::seal_dag", dag),
                             ("::assign_pairs", pair), ("::seal_long_flat", hill)):
            require(any(tag in i.text for i in calls(code)) == present, (arm, tag))
    check(names[PREFIX + "begin_inline_reset"])
    require((crossings == 0) == (build == "jcc32"), (build, crossings))
    print(f"PASS. {len(arms)} distinct arms. {len(checked)} linked functions with identical ISA permissions."
          f" {crossings} conditional jumps touch or cross a 32B boundary.")


if __name__ == "__main__":
    report(sys.argv[1], sys.argv[2])
