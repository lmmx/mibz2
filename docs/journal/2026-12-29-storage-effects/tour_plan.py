"""Executable design experiment. Python 3.10+, standard library.
Run python3 tour_plan.py to check the model and emit tour_variants.rs next to this file.
If rustc is on PATH it also compiles and runs the generated Rust tests.

Scope: the nonempty unread suffix at mibz2 v0.5.25's evacuate_to_edges,
spell_evac_u32 and finish, after the page-order iterator supplies its codes.
https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/out_tail_tour.rs
https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/osf-production-port/README.md
The example uses an input slice for that iterator, exact byte spelling and caller-
provided storage. It models only evacuation traffic. No allocation, page traversal,
dictionary, repeat, cache or time costs are included. A reference to a logical
version is an obligation to preserve its value even on an uncommon branch.
"""
from dataclasses import dataclass
from enum import Enum
from itertools import product
from pathlib import Path
from shutil import which
from subprocess import run
from tempfile import TemporaryDirectory


@dataclass(frozen=True)
class Region:
    name: str
    width: int  # bytes per element

    @property
    def rust(self):
        return f"u{8*self.width}"


SOURCE = Region("codes", 2)
EDGES = Region("edges", 4)
PRIVATE = Region("scratch", 2)
HISTORY = Region("history", 2)


@dataclass(frozen=True)
class Value:
    region: Region
    version: str


INPUT = Value(SOURCE, "unread")
LINKS = Value(EDGES, "links")


class Exit(Enum):
    REPEAT = "repeat"
    RETRY = "retry"


@dataclass(frozen=True)
class Move:
    src: Value
    dst: Value


@dataclass(frozen=True)
class Spell:
    src: Value


@dataclass(frozen=True)
class Finish:
    short: Exit


Plan = tuple[Move, Spell, Finish]


def plan(place: Region, short: Exit) -> Plan:
    saved = Value(place, "evacuated")
    return Move(INPUT, saved), Spell(saved), Finish(short)


class Stale(ValueError):
    pass


def require(env, key, wanted):
    actual = env.get(key)
    if actual != wanted:
        raise Stale(f"{key}: need {wanted}, found {actual}")


def check(p: Plan):
    # Abstract execution on the nonempty crossing branch. A single clobbered
    # link invalidates the whole-table capability. Retry reads it on short exit.
    m, s, f = p
    assert m.src == INPUT and m.dst.region in (EDGES, PRIVATE)
    assert m.dst.version == "evacuated" and m.src.region.width <= m.dst.region.width
    assert isinstance(f.short, Exit)
    env = {SOURCE: INPUT.version, EDGES: LINKS.version}
    require(env, m.src.region, m.src.version)
    env[m.dst.region] = m.dst.version
    require(env, s.src.region, s.src.version)
    if f.short == Exit.RETRY:
        require(env, LINKS.region, LINKS.version)


@dataclass(frozen=True)
class Site:
    """One access site owns its concrete address, element type and event."""
    op: str
    region: Region

    def event(self, i):
        r = self.region
        return (self.op, r.name, i*r.width, r.width)

    def rust(self):
        r = self.region
        action = (f"let code = {r.name}[i];" if self.op == "R"
                  else f"{r.name}[i] = code as {r.rust};")
        return action + f"""
        log(('{self.op}', "{r.name}", i*{r.width}, {r.width}));"""


def sites(p):
    """Two loop bodies shared by the Rust emitter and the access interpreter."""
    check(p)
    move, spell, _ = p
    return ((Site("R", move.src.region), Site("W", move.dst.region)),
            (Site("R", spell.src.region),))


def interface(p: Plan, m: int, k: int):
    """Ordered source-level accesses. k codes consumed out of m evacuated."""
    assert 0 <= k <= m and m > 0
    for body, count in zip(sites(p), (m, k)):
        for i in range(count):
            for site in body:
                yield site.event(i)


def emit(body):
    return "\n        ".join(site.rust() for site in body)


def model(p: Plan, codes, words, prefix, n):
    check(p)
    m, s, f = p
    assert 0 <= len(prefix) < n and codes and all(words)
    mem = {SOURCE: codes, EDGES: [None]*len(codes), PRIVATE: [None]*len(codes)}
    out = bytearray(prefix)
    k = 0
    for i, code in enumerate(mem[m.src.region]):
        assert 0 <= code <= 65535
        mem[m.dst.region][i] = code
    for code in mem[s.src.region]:
        if len(out) == n:
            break
        out.extend(words[code][:n-len(out)])
        k += 1
    events = list(interface(p, len(codes), k))
    if len(out) < n and f.short == Exit.RETRY:
        return None, events  # caller can restart with the intact table
    period = len(out)
    for i in range(period, n):
        out.append(out[i-period])
    return bytes(out), events


def rust(p: Plan, name: str):
    """Emit one concrete loop nest. A no-op event closure gives the plain variant."""
    check(p)
    m, s, f = p
    a, b = m.src.region, m.dst.region
    copy_body, spell_body = sites(p)
    tail = ("if d < out.len() { return false; }" if f.short == Exit.RETRY else
            "for i in d..out.len() { out[i] = out[i-d]; }")
    return f'''
pub fn {name}(
    {a.name}: &[{a.rust}], {b.name}: &mut [{b.rust}], words: &[&[u8]],
    out: &mut [u8], mut d: usize, mut log: impl FnMut(Event)
) -> bool {{
    assert!(d < out.len() && !{a.name}.is_empty() && {b.name}.len() >= {a.name}.len());
    for i in 0..{a.name}.len() {{
        {emit(copy_body)}
    }}
    for i in 0..{a.name}.len() {{
        if d == out.len() {{ break; }}
        {emit(spell_body)}
        let word = words[code as usize];
        assert!(!word.is_empty());
        let len = word.len().min(out.len()-d);
        out[d..d+len].copy_from_slice(&word[..len]);
        d += len;
    }}
    {tail}
    true
}}
'''


def rust_test(p, name):
    # Independent spelling oracle for a nonempty pre-crossing prefix.
    cases = ""
    for n in (2, 4, 6, 10):
        got, events = model(p, [0, 1], [b"bc", b"def"], b"a", n)
        expected = f'assert_eq!(&out[..], &b"{got.decode()}"[..]);' if got else ""
        event_list = ", ".join(f"('{op}', \"{r}\", {i}, {w})" for op,r,i,w in events)
        cases += f'''
    {{
        let mut out = [0u8; {n}];
        out[0] = b'a';
        let mut events = Vec::new();
        let ok = {name}(&[0,1], &mut [0;2], &[b"bc", b"def"],
                        &mut out, 1, |e| events.push(e));
        assert_eq!(ok, {str(got is not None).lower()});
        {expected}
        assert_eq!(events, vec![{event_list}]);
    }}
'''
    return f"#[test]\nfn check_{name}() {{\n{cases}}}\n"


def upigz_check(capacity, physical, logical=3, window=32768):
    """One distance-one splat at stream offset W, followed by a max-distance match.
    Give the last history symbol X and slot 3 Y. Earlier identities matter here.
    The old window occupies positions [0,W). Ignore wrap splitting in this witness.
    """
    assert capacity >= window and logical <= physical <= capacity
    env = {(HISTORY, i): i for i in range(window)}
    for i in range(physical):
        env[HISTORY, (window+i) % capacity] = window-1  # copy X
    # Next match has length 3 and distance W. Its first source is old position 3.
    for j in range(logical, logical+3):
        require(env, (HISTORY, j % capacity), j)


def regression():
    """Recreate the first off_cycle_thick_strip_is_exact column.
    v0.5.25 src/open/{spirals.rs,b5.rs}. Check the marked cycle by direct
    inverse BWT. Use a deliberately simple byte dictionary at the handoff.
    No claim to have executed Open's induction, page placement or stock retry.
    """
    seed = 0x6f666663

    def below(n):
        nonlocal seed
        seed = (seed * 6364136223846793005 + 1442695040888963407) % (1 << 64)
        return (seed >> 33) % n

    vocab = [bytes(97+below(26) for _ in range(3+below(7))) for _ in range(20)]
    t = bytearray()
    n = 200000
    while len(t) < n:
        t.extend(vocab[below(20)]+b" ")
    t = t[:n]
    # Sort rotations by doubling the known prefix length.
    rank, order, step = list(t), list(range(n)), 1
    while True:
        def key(i):
            return rank[i], rank[(i+step) % n]
        order.sort(key=key)
        new = [0]*n
        for a, b in zip(order, order[1:]):
            new[b] = new[a] + (key(a) != key(b))
        rank = new
        if rank[order[-1]] == n-1 or step >= n:
            break
        step *= 2
    col = bytearray(t[i-1] for i in order)
    root = order.index(0)
    at = sum(c < 0x60 for c in col)
    col[at:at] = b"`"*1000
    root += 1000 * (root >= at)
    psi = sorted(range(len(col)), key=col.__getitem__)
    assert all(psi[i] == i for i in range(at, at+1000))
    pos, cycle = root, bytearray()
    for _ in range(len(col)):
        pos = psi[pos]
        cycle.append(col[pos])
        if pos == root:
            break
    assert cycle == t and len(cycle) < len(col)
    want = bytearray(cycle)
    for _ in range(len(col)-len(cycle)):
        pos = psi[pos]
        want.append(col[pos])
    # Isolate the decision after a stipulated crossing. Last 256 bytes
    # represented as single-byte words. Prefix is part of the repeat period.
    words = [bytes([v]) for v in range(256)]
    for dest in (PRIVATE, EDGES):
        got, _ = model(plan(dest, Exit.REPEAT), cycle[-256:], words,
                       cycle[:-256], len(col))
        assert got == want
    got, _ = model(plan(PRIVATE, Exit.RETRY), cycle[-256:], words,
                   cycle[:-256], len(col))
    assert got is None
    print(f"Recreated column: {len(col)} rows, cycle {len(cycle)}, "
          f"repeat {len(col)-len(cycle)}, both finishing variants exact")


def main():
    src = """// Generated by tour_plan.py. Run rustc --edition=2021 --test tour_variants.rs
// to build tests. A false result requests retry. The caller then discards out.
// Input codes are in spelling order, valid, and denote nonempty byte strings.
// Events cover named source and evacuation arrays only, in byte units.
pub type Event = (char, &'static str, usize, usize);
"""
    if not __debug__:
        raise RuntimeError('Run without -O so that checks are enabled')
    regression()
    tested = 0
    for b, short in product((PRIVATE, EDGES), Exit):
        name = f"via_{b.name}_{short.value}"
        p = plan(b, short)
        try:
            check(p)
        except Stale as err:
            assert (b, short) == (EDGES, Exit.RETRY)
            print(name, "REJECT", err)
            continue
        assert (b, short) != (EDGES, Exit.RETRY)
        src += rust(p, name) + rust_test(p, name)
        print(name, "ACCEPT", "traffic for m=k=256:",
              sum(e[-1] for e in interface(p, 256, 256)), "bytes")
        words = [b"x", b"ab", b"cdef"]
        for length in range(1, 5):
            for codes in product(range(len(words)), repeat=length):
                for prefix in (b"", b"abc"):
                    cycle = prefix+b"".join(words[v] for v in codes)
                    for n in range(len(prefix)+1, len(prefix)+19):
                        got, events = model(p, codes, words, prefix, n)
                        want = (cycle*n)[:n]
                        if len(cycle)<n and short == Exit.RETRY:
                            want = None
                        assert got == want
                        k = 0
                        d = len(prefix)
                        while k < length and d < n:
                            d += len(words[codes[k]])
                            k += 1
                        assert sum(e[-1] for e in events) == 2*length+b.width*(length+k)
                        tested += 1
    # An example of a different rejected composition. Spell must consume
    # the version produced by this plan, even when both arrays have space.
    m, _, f = plan(PRIVATE, Exit.REPEAT)
    try:
        check((m, Spell(Value(EDGES, "evacuated")), f))
    except Stale:
        pass
    else:
        raise AssertionError("stale spelling input accepted")
    print(tested, "model comparisons passed")
    # For u16, PW=4 and the distance-one path unconditionally stores 4 words.
    # Compare the linear lowering, the unsafe modulo mapping, exact stores,
    # and a larger modulus. These are checks on one witness only.
    for capacity, physical, ok in [(32768+320, 16, True), (32768, 16, False),
                                   (32768, 3, True), (32781, 16, True)]:
        try:
            upigz_check(capacity, physical)
        except Stale as err:
            assert not ok
            print("upigz witness rejected:", err)
        else:
            assert ok
            print("upigz witness passes for", capacity, "slots,", physical, "stores")
    path = Path(__file__).with_name("tour_variants.rs")
    if path.exists() and path.read_text() != src:
        raise FileExistsError(f'Refusing to replace different contents at {path}')
    if not path.exists():
        path.write_text(src)
    if which("rustc"):
        with TemporaryDirectory() as tmp:
            binary = Path(tmp)/"check"
            run(["rustc", "--edition=2021", "--test", str(path), "-o", str(binary)], check=True)
            run([str(binary)], check=True)
    else:
        print("No rustc on PATH. Rust emitted, not compiled.")


if __name__ == "__main__":
    main()
