"""Check paired SIMD code. Count a routed short loop, not whole symbol text."""
from collections import deque
import json
import re

from codegen import functions
from lab import FLAGS, HOME, digest
from stage import AOT, tree


def lines(body):
    stream = []
    for line in body.splitlines():
        m = re.match(r"\s*([0-9a-f]+):\s+(.*)$",line)
        if m:
            op = " ".join(m[2].split())
            stream.append((int(m[1],16),op))
    return stream


def short_path(stream):
    """Shortest branch cycle containing one u16 read and an XMM output store.

    Ignore any path through a call or YMM copy. Fail closed on multiple
    different short cycles, unrolling or changed code generation.
    """
    steps = dict(stream)
    nxt = {a:y for (a,_),(y,_) in zip(stream,stream[1:])}
    def edges(pc):
        op=steps[pc]
        if op.startswith(("call","ret","ud2","int3")) or "ymm" in op:
            return []
        jumps=[]
        if op.startswith("j"):
            target=op.split()[1]
            if re.fullmatch("[0-9a-f]+",target):
                jumps.append(int(target,16))
        if not op.startswith("jmp") and pc in nxt:
            jumps.append(nxt[pc])
        return [x for x in jumps if x in steps]

    words = [pc for pc,op in stream if re.search(r"^movzx [^,]+,WORD PTR ",op)]
    stores = {pc for pc,op in stream if re.search(r"^v?mov\w+ XMMWORD PTR \[[^\]]+\],xmm",op)}
    choices = []
    for start in words:
        queue = deque([(start, (), False)])
        seen = set()
        while queue:
            pc, old, done = queue.popleft()
            if pc==start and done and old:
                choices.append(old)
                break
            if (pc,done) in seen or len(old)>60:
                continue
            seen.add((pc,done))
            for x in edges(pc):
                queue.append((x,old+(pc,),done or pc in stores))
    assert choices, (words, stores)
    path = min(choices,key=len)
    assert sum(pc in words for pc in path)==1 and sum(pc in stores for pc in path)==1
    assert sum(1 for z in choices if len(z)==len(path))==1
    return [f"{pc:x} {steps[pc].split(' <')[0]}" for pc in path]


def find(symbols, name):
    hits = [v for k,v in symbols.items() if k.replace(">::","::").endswith(name)]
    assert len(hits)==1,(name,len(hits))
    return lines(hits[0][1])


def get(exe, arm):
    listing = functions(exe)
    page = "spell_inline_long_avx2" if arm=="control" else "settled::page"
    crc = {"control":"crc::update_with", "J129":"settled::fold::four",
           "W65":"settled::fold::weighted"}[arm]
    f = find(listing,page)
    c = find(listing,crc)
    path = short_path(f)
    stores = [f"{a:x} {v}" for a,v in f if re.match("vmov.* YMMWORD PTR ",v)]
    products = [f"{a:x} {v}" for a,v in c if "pclmul" in v]
    assert stores and products
    calls = [f"{a:x} {v}" for a,v in f if v.startswith("call")]
    return dict(binary=digest(exe), page=page, fold=crc,
                operations=len(path), short_cycle=path,
                short_branches=sum(x.split()[1].startswith("j") for x in path),
                short_stack=sum("[rsp" in x for x in path),
                page_calls=calls, long_store_sites=stores, multiply_sites=products)


def main():
    data = {}
    for layout in FLAGS:
        data[layout] = {}
        for arm in ("control","J129","W65"):
            path = tree(arm,"code") / f"target-aot-{layout}/release/sq_driver"
            data[layout][arm] = get(path,arm)
    # Bind to the compiler records rather than assuming directory names
    # establish target-feature parity.
    records=[json.loads(x) for x in (HOME/"aot-code.out").read_text().splitlines()]
    for layout, arms in data.items():
        for arm, item in arms.items():
            r, = [rec for rec in records if rec["src"]=="v1-code-"+arm and rec["layout"]==layout]
            assert r["binary"]==item["binary"]
            assert r["flags"]==(FLAGS[layout]+" "+AOT).strip()
            assert not r["observe"]
    assert len({(r["lock"],r["rustc"]) for r in records})==1
    print(json.dumps(data,indent=2,sort_keys=True))


if __name__=="__main__":
    main()
