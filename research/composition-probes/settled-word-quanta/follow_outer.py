"""F35. Compare compiled symbols and retain each altered function for static checks."""

from __future__ import annotations

import argparse
import json

from codegen import functions
from follow_patch import MODES, REF
from follow_trial import ROOT, tree
from lab import FLAGS, HOME, RUST, digest
from reuse_outer import chunks, code, hashcode, listing, reference, relative
from stage import AOT
from tail_lowering import match as parent


def match(arm, l):
    if arm == REF:
        return parent(arm, l)
    root = tree(arm, "code")
    exe = root / f"target-aot-{l}/release/sq_driver"
    records = [json.loads(x) for x in (HOME / "f35-code.out").read_text().splitlines()]
    (item,) = [r for r in records if r["src"] == root.name and r["layout"] == l]
    assert not item["observe"] and item["binary"] == digest(exe) and item["rustc"] == RUST
    assert item["flags"] == (FLAGS[l] + " " + AOT).strip()
    assert item["lock"] == digest(root / "Cargo.lock")
    return exe


def unit(name):
    if "settled::group::Front" in name and name.endswith("::grow_one"):
        return "grow"
    for key, short in [
        ("Program>::capture", "capture"),
        ("settled::group::page", "page"),
        ("settled::prepare", "prepare"),
    ]:
        if name.endswith(key):
            return short
    if "induced_out_scratch_flat_with" in name:
        return "seal-" + hashcode([name])[:8]
    return None


def path(tag, l, f):
    return HOME / f"f35-{tag}-{l}-{f}.asm"


def compare(arm, l, strict):
    exe = match(arm, l)
    orig = reference(l)
    new = chunks(functions(exe))
    assert new.keys() == orig.keys(), (new.keys() - orig.keys(), orig.keys() - new.keys())
    items = {}
    changed = []
    for name, body in sorted(new.items()):
        f = code(body)
        a = orig[name]
        x = relative(a)
        y = relative(f)
        same = x == y
        obj = unit(name)
        if not same:
            changed.append(obj)
            print(l, arm, obj or name, len(x), len(y), flush=True)
            if strict:
                assert obj, name
        if obj:
            for key, b in [(arm, f), (REF, a)]:
                file = path(key, l, obj)
                if file.exists():
                    assert file.read_text() == listing(b)
                else:
                    file.write_text(listing(b))
        items[name] = dict(
            parent=len(x), current=len(y), same=same, sha=hashcode(y), before=hashcode(x), unit=obj
        )
    print(l, arm, len(new) - len(changed), "of", len(new), "equal", flush=True)
    assert "page" in changed and "prepare" in changed
    for keyword in (
        "Program>::record",
        "Program>::emit",
        "settled::emit",
        "::compute::<true>",
        "::compute::<false>",
        "settled::exact",
        "::emit_band_range_hits",
        "crc::update_with",
        "::append_elements",
        "interval_rle::edited_length",
    ):
        assert sum(k.endswith(keyword) for k in items) == 1
    return dict(
        arm=arm, layout=l, binary=digest(exe), reference=digest(match(REF, l)), symbols=items
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--strict", action="store_true")
    args = p.parse_args()
    for l in args.layout:
        for arm in args.arm:
            d = compare(arm, l, args.strict)
            (ROOT / f"outside-{arm}-{l}.json").write_text(
                json.dumps(d, indent=1, sort_keys=True) + "\n"
            )
