"""Tour plan search, no Rust build or timing. Run in a mibz2 checkout with
python3 -B residual_search.py (Python 3.11+, NumPy for the repo dstl reader).
The original checker is imported unchanged. All addresses here are synthetic.
"""
from dataclasses import dataclass, replace
from importlib.util import module_from_spec, spec_from_file_location
from itertools import product
from pathlib import Path
from tempfile import TemporaryDirectory
import csv
import re
import struct
import sys

import tour_plan as old
import quantale_check as q

ROOT = Path(__file__).resolve().parents[3]
COST = ROOT / "research/cost-map"
SCREEN = ROOT / "research/explorations/hot-loop-chain-spelling/spell-screen/src/main.rs"
READER = ROOT / "research/explorations/projected-ideas/scripts/dstl.py"


def module(name, path):
    spec = spec_from_file_location(name, path)
    mod = module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod


@dataclass(frozen=True)
class Copy:
    src: str
    dst: str
    count: int
    read: int
    write: int
    start: int = 0  # source byte offset

    def __post_init__(self):
        assert self.src != self.dst and self.count > 0 and self.start >= 0
        assert 0 < self.read <= self.write

    def sources(self):
        # Simultaneous substitution. No alias or overlap within one transfer.
        for i in range(self.count):
            for j in range(self.write):
                yield ((self.dst, i*self.write+j),
                       (self.src, self.start+i*self.read+j) if j < self.read else None)


@dataclass(frozen=True)
class Spell:
    region: str
    width: int
    consumed: int


@dataclass(frozen=True)
class Need:
    region: str
    size: int  # caller requires the original bytes, no caller traffic charged


def demands(op):
    if isinstance(op, Need):
        for i in range(op.size):
            yield (op.region, i), (op.region, i)
    else:
        assert isinstance(op, Spell)
        for i in range(op.consumed):
            for j in range(op.width):
                yield (op.region, i*op.width+j), (("codes", i*2+j) if j < 2 else ZERO)


ZERO = ("constant", 0)


def entry(m):
    # Include at least one untouched link beyond the widest write.
    return {(r, i): (r, i) for r, n in (("codes", 2*m), ("edges", 4*(m+1)))
            for i in range(n)}


def run(state, ops):
    """Forward complete-plan oracle. Values are original byte identities."""
    state = state.copy()
    for op in ops:
        if isinstance(op, Copy):
            for dest, src in op.sources():
                if src is not None and src not in state:
                    raise old.Stale(f"missing {src}")
                state[dest] = ZERO if src is None else state[src]
        else:
            for addr, wanted in demands(op):
                old.require(state, addr, wanted)
    return state


def accepts(state, ops):
    try:
        run(state, ops)
        return True
    except old.Stale:
        return False


def requirements(ops):
    """Pull a suffix's reads back to its entry. None means impossible.
    A value of '*' needs any initialised byte. Other values require exact origins.
    """
    req = {}

    def add(addr, want):
        was = req.get(addr, "*")
        if was != "*" and want != "*" and was != want:
            return False
        req[addr] = want if was == "*" else was
        return True

    for op in reversed(ops):
        if isinstance(op, Copy):
            for dest, src in op.sources():
                want = req.pop(dest, "*")
                if src is None:
                    if want not in ("*", ZERO):
                        return None
                elif not add(src, want):
                    return None
        else:
            for addr, want in demands(op):
                if not add(addr, want):
                    return None
    return req


def permits(state, req):
    return req is not None and all(a in state and (v == "*" or state[a] == v)
                                   for a, v in req.items())


def paths(m, k, region, width, saved=0):
    """Prefix, abstract consumer, and a menu of short exits. Normal exit is empty."""
    assert m > 0 and 0 <= k <= m and width in (2, 4) and 0 <= saved <= 4*m
    save = (Copy("edges", "backup", saved, 1, 1),) if saved else ()
    prefix = save + (Copy("codes", region, m, 2, width),)
    spell = Spell(region, width, k)
    retry = (Need("edges", 4*(m+1)),)
    exits = {"repeat": (), "retry": retry}
    if saved:
        exits["restore"] = (Copy("backup", "edges", saved, 1, 1),) + retry
    return prefix, spell, exits


def sites(op):
    if isinstance(op, Copy):
        return (("R", op.src, op.read, op.start), ("W", op.dst, op.write, 0)), op.count
    if isinstance(op, Spell):
        return (("R", op.region, op.width, 0),), op.consumed
    assert isinstance(op, Need)
    return (), 0


def counts(ops):
    loads = stores = copied = 0
    extent = {}
    for op in ops:
        body, n = sites(op)
        for action, r, width, base in body:
            extent[r] = max(extent.get(r, 0), base+n*width)
            if action == "R":
                loads += n*width
            else:
                stores += n*width
        if isinstance(op, Copy) and op.read == op.write:
            copied += n*op.read
    # Distinct dedicated arrays provisioned for the path. No allocator model.
    extra = sum(n for r, n in extent.items() if r not in ("codes", "edges"))
    return loads, stores, extra, copied


def events(ops):
    for stage, op in enumerate(ops):
        body, n = sites(op)
        for i in range(n):
            for action, r, width, base in body:
                yield stage, action, r, base+i*width, width


def trace_test(ops):
    """Serialize a logical trace and check it through the repo's numpy reader."""
    rows = list(events(ops))
    sizes = {}
    for _, _, r, start, w in rows:
        sizes[r] = max(sizes.get(r, 0), start+w)
    bases = {}
    a = 0x100000
    header = ["dstl 1", "meta model residual_search.py synthetic m=257 k=257",
              "meta scope scalar contiguous accesses only, no actual decoder recording",
              "meta check version and width checks, no production output check"]
    for i, (r, n) in enumerate(sizes.items()):
        bases[r] = a
        header.append(f"region {i} {r} {a:#x} {n}")
        a += (n+4095)//4096*4096
    header += [f"stage {i} op{i}" for i in range(len(ops))]
    header += [f"records {len(rows)}", "end", ""]
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "sample.dstl"
        with path.open("wb") as out:
            out.write("\n".join(header).encode())
            for stage, action, r, off, width in rows:
                out.write(struct.pack("<QIHBB", bases[r]+off, 0xffffffff,
                                      width, int(action == "W"), stage))
        hdr, recs = module("journal_dstl", READER).read(path)
        assert len(recs) == len(rows)
        for row, (stage, action, r, off, w) in zip(recs, rows):
            assert tuple(map(int, row)) == (hdr["regions"][r][0]+off,
                                            0xffffffff, w, int(action == "W"), stage)
        print("dstl round trip:", len(recs), "records,", int(recs["size"].sum()), "bytes")


def four():
    seen = ok = compared = 0
    archived = Path(__file__).with_name("tour_variants.rs").read_text()
    for place, short in product((old.PRIVATE, old.EDGES), old.Exit):
        p = old.plan(place, short)
        prefix, spell, exits = paths(256, 256, place.name, place.width)
        ops = prefix + (spell,) + exits[short.value]
        try:
            old.check(p)
        except old.Stale:
            valid = False
        else:
            valid = True
        bound = q.residual(q.K if place == old.EDGES else q.I, q.A)
        allowed = q.le(q.R if short == old.Exit.RETRY else q.I, bound)
        assert allowed == valid == accepts(entry(256), ops)
        seen += 1
        ok += valid
        if not valid:
            try:
                list(old.interface(p, 256, 256))
            except old.Stale:
                pass
            else:
                raise AssertionError("invalid plan priced through archived interface")
        else:
            assert old.rust(p, f"via_{place.name}_{short.value}") in archived
            for k in (0, 1, 255, 256):
                branch = prefix + (replace(spell, consumed=k),) + exits[short.value]
                assert [row[1:] for row in events(branch)] == list(old.interface(p, 256, k))
                compared += 1
    assert (seen, ok) == (4, 3)
    print("three archived Rust bodies matched, stale plan blocked on interface iteration")
    print("archived:", seen, "plans,", ok, "admitted,", compared, "ordered event comparisons")

def controls():
    checked = 0
    for m in range(1, 10):
        for w in (2, 4):
            for n in range(1, 4*m+1):
                prefix, spell, menus = paths(m, m, "edges", w, n)
                state = run(entry(m), prefix)
                for size in sorted({1, n, n+1, w*m}):
                    tail = (replace(menus["restore"][0], count=size),) + menus["retry"]
                    ops = prefix + (spell,) + tail
                    # For this bounded family, saving and restoring aligned byte
                    # prefixes succeeds iff every overwritten byte is covered.
                    good = w*m <= size <= n
                    assert accepts(entry(m), ops) == good
                    assert permits(state, requirements((spell,) + tail)) == good
                    assert permits(entry(m), requirements(ops)) == good
                    checked += 1
    print("save/restore coverage combinations:", checked)

    m = 257
    prefix, spell, menu = paths(m, m, "edges", 2, 2*m)
    save, move = prefix
    restore, retry = menu["restore"]
    call = (retry,)
    full = (save, move, spell, restore, retry)
    invalid = {
        "bare retry": (move, spell, retry),
        "one byte short": (save, move, spell, replace(restore, count=2*m-1), retry),
        "wrong origin": (replace(save, start=1), move, spell, restore, retry),
        "backup clobbered": (save, move, spell, save, restore, retry),
        "restore too soon": (save, move, restore, spell, retry),
        "restore too late": (save, move, spell, retry, restore),
    }
    for name, ops in invalid.items():
        assert not permits(entry(m), requirements(ops))
        try:
            run(entry(m), ops)
        except old.Stale as exc:
            print("reject", name, str(exc))
        else:
            raise AssertionError(name)
    # This control asks only whether the caller's required source survived.
    # It does not implement re-inversion from runs.
    rebuild = (Need("runs", 1),)
    after = run(entry(m), (move, spell))
    assert not accepts(after, call) and not accepts(after, rebuild)
    assert accepts({**after, ("runs", 0): ("runs", 0)}, rebuild)
    assert accepts(entry(m), full)
    # An independent bulk-copy witness with a partial final u32 and a sentinel.
    before = bytes((i*37+11) % 256 for i in range(4*(m+1)))
    codes = b"".join(i.to_bytes(2, "little") for i in range(m))
    links = bytearray(before)
    saved = links[:len(codes)]
    links[:len(codes)] = codes
    assert links != before and links[len(codes):] == before[len(codes):]
    links[:len(codes)] = saved
    assert links == before
    trace_test(full)


def family():
    # Metadata only. Do not claim each microkernel implements a new exit.
    src = SCREEN.read_text()
    arms = re.findall(r'\("(T\d+)", t\d+::run\)', src)
    assert arms == [f"T{i}" for i in range(7)]
    for arm in arms:
        assert f"fn {arm.lower()}_spell_evac" in src
    assert src.count("= shared_evacuate_to_edges_u16(") == 14
    m = 257
    start = entry(m)
    def prefixes():
        for saved in (0, 2*m):
            yield saved, paths(m, m, "edges", 2, saved)

    def bind(saved, name, prefix, spell, suffix):
        # A binding is a request for one realisation, not a Rust program.
        for arm in arms:
            yield (saved, name, arm), prefix + (spell,) + suffix

    complete = [pair for saved, (prefix, spell, menu) in prefixes()
                for name, suffix in menu.items()
                for pair in bind(saved, name, prefix, spell, suffix)]
    whole = {key for key, ops in complete if accepts(start, ops)}
    grouped = []
    groups = 0
    for saved, (prefix, spell, menu) in prefixes():
        for name, suffix in menu.items():
            groups += 1
            if accepts(start, prefix + (spell,) + suffix):
                grouped.extend(bind(saved, name, prefix, spell, suffix))

    early = []
    queries = 0
    for saved, (prefix, spell, menu) in prefixes():
        state = run(start, prefix)
        # Requires a speller that frames links and backup. Check its common
        # input once and restrict the exit menu before asking for kernels.
        assert permits(state, requirements((spell,)))
        for name, suffix in menu.items():
            queries += 1
            if permits(state, requirements(suffix)):
                early.extend(bind(saved, name, prefix, spell, suffix))
    assert grouped == early and {key for key, ops in early} == whole
    assert len(whole) == len(early) == 21
    print("Track T:", arms)
    print("whole:", len(complete), "bindings,", len(whole), "accepted")
    print("grouped:", groups, "representatives,", len(grouped), "bindings")
    print("early: 2 prefix states,", queries, "suffix queries,", len(early), "bindings")
    # Fixed stock retry, no backup, no fresh constructor. No admissible exit.
    prefix, _, exits = paths(m, m, "edges", 2)
    assert not any(permits(run(start, prefix), requirements(ops))
                   for name, ops in exits.items() if name != "repeat")


def prices():
    with (COST/"results/block-costs.tsv").open() as f:
        ms = [int(row["evac_codes"]) for row in csv.DictReader(f, delimiter="\t")
              if row["is_open"] == "1"]
    assert len(ms) == 233 and all(ms)
    print("TSV:", len(ms), "Open blocks,", sum(ms), "codes,", sum(m%2 for m in ms),
          "odd, min/max", min(ms), max(ms))
    # Never invoke the planner's missing-input auto-calibration.
    for name in ("i9-prices", "i9-floors", "release-prices"):
        if not (COST/f"results/{name}.json").is_file():
            raise FileNotFoundError(name)
    planner = module("journal_plan", COST/"plan.py").CostPlanner(release="0.5.35")
    assert [int(r["evac_codes"]) for r in planner.block_rows] == ms
    for region, w, save in [("scratch", 2, False), ("scratch", 4, False),
                            ("edges", 4, False), ("edges", 2, False),
                            ("edges", 4, True), ("edges", 2, True)]:
        for exit_name in (["normal", "restore"] if save else ["normal"]):
            total = peak = copy_delta = 0
            for m in ms:
                prefix, spell, menu = paths(m, m, region, w, w*m if save else 0)
                ops = prefix + (spell,) + menu.get(exit_name, ())
                reads, writes, space, copied = counts(ops)
                base = counts((prefix[-1], spell))
                copy_delta += copied-base[-1]
                total += reads+writes
                peak = max(peak, space)
                assert reads+writes == 2*m+2*w*m+2*(copied-base[-1])
            price, _ = planner.price_ops_ms_x1({"seq_memcpy_dram_byte": copy_delta}, "1t")
            print(region, w, "save" if save else "bare", exit_name, "access", total,
                  "peak", peak, "extra copy payload", copy_delta, "DRAM scenario ms", f"{price:.6f}")
    print("packed extra backup bytes if whole-link rounded:", 2*sum(m%2 for m in ms))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O")
    four()
    controls()
    family()
    prices()
