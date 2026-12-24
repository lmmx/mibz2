"""Price the unchanged release Narrow symbol. No source probes or cycle estimates."""

from pathlib import Path
from collections import Counter
from hashlib import sha256
import re, sys, csv, subprocess as sp

here = Path(__file__).resolve().parent
events = "Ir Dr Dw I1mr D1mr D1mw ILmr DLmr DLmw".split()
ids = [0, 2, 85, 143, 207, 210]


# Half-open ranges in the original rustc 1.99.1 Narrow symbol. The outer
# point of inlining and complete loop bodies govern, including locations that
# have no line table record. The second ordinate partitions within the phase.
def region(pc):
    if pc < 0x0197:
        return "setup", "strips_entry"
    if pc < 0x052B:
        return "setup", "domain"
    if pc < 0x082D:
        return "setup", "image"
    if pc < 0x0AAB:
        return "setup", "close"
    if pc < 0x1FBE:
        assert pc < 0x10E0  # no arena grow or spiral path here
        if 0x0FA6 <= pc < 0x100C:
            return "elim", "move_x"
        if 0x0CD5 <= pc < 0x0D4C:
            return "elim", "move_y"
        if 0x101A <= pc < 0x106C or 0x0BBD <= pc < 0x0BE1:
            return "elim", "tie_extra"
        if 0x0C00 <= pc < 0x0CCC or 0x0D5E <= pc < 0x0F9D or 0x1075 <= pc < 0x10D0:
            if pc < 0x0C40 or pc == 0x0CC9:
                return "elim", "word_inputs"
            if 0x0C9B <= pc < 0x0CC9 or 0x0E3A <= pc < 0x0F41:
                return "elim", "short_payload"
            if 0x0F41 <= pc < 0x0F9D:
                return "elim", "write_rule"
            return "elim", "rule_length"
        return "elim", "remaining"
    if pc < 0x1FD4:
        return "elim", "exit"
    if pc < 0x20E9:
        return "bottom", "coordinates"
    if pc < 0x2203:
        return "tables", "init"
    if pc < 0x2333:
        return "top", "bands"
    if pc < 0x2416:
        return "top", "stats"
    if pc < 0x24D5:
        return "dict", "keys"
    if pc < 0x2955:
        return "dict", "expand"
    if pc < 0x2C1B:
        return "dict", "intern"
    if pc < 0x2CB6:
        return "top", "advance"
    if pc < 0x2DE1:
        return "dict", "intern"
    assert pc <= 0x2E00
    return "top", "return"


def machine(binary):
    sym = sp.check_output(["nm", "-nS", "-C", binary], text=True)
    found = re.findall(
        r"^(\w+) (\w+) t <mibz2::open::Kernel>::induced_with::<mibz2::open::endpoint::Narrow>$",
        sym,
        re.M,
    )
    ((base, n),) = found
    base = int(base, 16)
    assert int(n, 16) == 0x3652
    listing = sp.check_output(
        [
            "objdump",
            "-d",
            "--no-show-raw-insn",
            "-Mintel",
            f"--start-address={base}",
            f"--stop-address={base + int(n, 16)}",
            binary,
        ],
        text=True,
    )
    ins = {
        int(k, 16) - base: v.split(" <")[0].strip()
        for k, v in re.findall(r"(?m)^ +([0-9a-f]+):\s+(.+)$", listing)
    }
    sig = "".join(f"{k:x} {v.split()[0]}\n" for k, v in ins.items() if k <= 0x2E00)
    digest = sha256(sig.encode()).hexdigest()
    return base, ins, digest


def counts(path):
    cg = path.read_text()
    assert "positions: instr line" in cg and "events: " + " ".join(events) in cg
    assert "desc: LL cache: 262144 B, 64 B, 4-way associative" in cg
    assert "D1 cache: 32768 B, 64 B, 8-way associative" in cg
    total = list(map(int, re.search(r"^totals: (.*)", cg, re.M)[1].split()))
    (entry,) = re.findall(
        r"^cfn=.*induced_with.*\ncalls=(\d+) (0x\w+) \d+ *\n0x\w+ \d+ (.+)", cg, re.M
    )
    assert list(map(int, entry[2].split())) == total
    return cg, total, int(entry[0]), int(entry[1], 16)


def parse(path, exe, number, details=None):
    source, totals, calls, addr = counts(path)
    base, ins, digest = machine(exe)
    assert base == addr and calls == number
    assert digest == "e0324647b59fee5144483b80ba7bcf14c6235242a081c724ef026d28793e5d40", digest
    on = False
    costs = {}
    direct = Counter()
    child = None
    for line in source.splitlines():
        if line.startswith("fn="):
            on = "induced_with" in line and "Narrow" in line
        if not on:
            continue
        if line.startswith("cfn="):
            callee = line[4:]
        elif line.startswith("calls="):
            child = callee
        elif line.startswith("0x") and len(line.split()) >= 3:
            site, lineno, *vec = line.split()
            v = list(map(int, vec))
            v += [0] * (len(events) - len(v))
            pc = int(site, 16) - base
            phase, part = region(pc)
            if child:
                assert ins[pc].startswith("call")
                if "memset" in child:
                    phase, part = "tables", "zero"
                elif "grow_one" in child or "reserve" in child:
                    phase, part = "alloc", "grow"
                elif "begin_inline" in child:
                    phase, part = "tables", "begin_inline"
                else:
                    assert "memcpy" in child or "memcmp" in child
            else:
                direct[pc] += v[0]
            if details is not None:
                details.append((hex(pc), lineno, phase, part, child or ins[pc], *v))
            costs.setdefault((phase, part), Counter()).update(dict(zip(events, v)))
            child = None
    assert [sum(row[k] for row in costs.values()) for k in events] == totals
    # No same-node branch. Each splice range executes once on the
    # corresponding kind of step, including every tie in move_x.
    for a, b, n in [(0xFA6, 0x100C, 24), (0xCD5, 0xD4C, 26)]:
        assert len([pc for pc in ins if a <= pc < b]) == n
        assert all(direct[pc] == direct[a] for pc in ins if a <= pc < b)
    assert direct[0xFA6] + direct[0xCD5] == direct[0xB11]
    return costs, direct


def read(path):
    with path.open() as f:
        return list(csv.DictReader(f))


def write(path, names, rows):
    with path.open("w") as f:
        w = csv.writer(f, lineterminator="\n")
        w.writerow(names)
        w.writerows(rows)


def report(work, driver, isolated, out):
    out.mkdir(parents=True, exist_ok=True)
    streak = read(here / "streaks/streak.csv")
    assert len(streak) == 233
    stock = {int(v["block"]): v for v in read(here.parent / "rounds/stock/open.csv")}
    assert list(stock) == ids
    details = []
    results = []
    pooled = {}
    for block in ["all", *ids]:
        many = block == "all"
        t, p = parse(
            work / ("stock.cg" if many else f"{block}.cg"),
            driver if many else isolated,
            233 if many else 1,
            details if many else None,
        )
        sub = streak if many else [streak[block]]
        for field, key in [
            ("steps", 0xB11),
            ("rules", 0xC40),
            ("short_rules", 0xC9B),
            ("ties", 0x101A),
            ("strict_y", 0xCD5),
            ("bands", 0x22BC),
        ]:
            assert sum(int(v[field]) for v in sub) == p[key], (block, field, p[key])
        if many:
            print(
                "Thick, surviving, initial nodes excluding sentinel, bands",
                p[0x13A],
                p[0x2C76],
                p[0x2C76] + p[0x101A],
                p[0x22BC],
            )
        else:
            assert p[0x13A] == int(stock[block]["thick"])
            assert p[0x2C76] == int(stock[block]["top_nodes"])
            assert p[0x2C76] + p[0x101A] == int(stock[block]["open_nodes"])
            for k, v in t.items():
                pooled.setdefault(k, Counter()).update(v)
        for (phase, part), v in sorted(t.items()):
            results.append([block, phase, part, *[v[e] for e in events]])
        if many:
            combined = t
    for (phase, part), v in sorted(pooled.items()):
        results.append(["six", phase, part, *[v[e] for e in events]])
    write(out / "phases.csv", ["scope", "phase", "part", *events], results)
    write(
        out / "addresses.csv",
        ["offset", "line", "phase", "part", "instruction_or_child", *events],
        details,
    )
    shifts = [v for v in details if v[4].split()[0] in {"and", "or", "shr", "shl"}]
    print(
        "All direct shifts and logical ops (and/or/shr/shl only), subset on moves and tie",
        sum(v[5] for v in shifts),
        sum(v[5] for v in shifts if v[3] in ("move_x", "move_y", "tie_extra")),
    )
    for scope, r in [("all", combined), ("six", pooled)]:
        ag = Counter()
        for (phase, part), v in sorted(r.items()):
            print(scope, phase, part, v["Ir"])
            ag[phase] += v["Ir"]
        print(scope, ag, sum(ag.values()))
        rows = streak if scope == "all" else [streak[k] for k in ids]
        n = lambda key: sum(int(v[key]) for v in rows)
        print(
            "strict full, repeated only, gate",
            24 * n("strict_x") + 26 * n("strict_y"),
            24 * (n("strict_x") - n("rotations_x")) + 26 * (n("strict_y") - n("rotations_y")),
            (sum(ag.values()) + 9) // 10,
        )


if __name__ == "__main__":
    report(*map(Path, sys.argv[1:]))
