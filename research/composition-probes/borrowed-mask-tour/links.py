"""Borrow the dead rule domain to bound packed induction, without any arena growth."""

from pathlib import Path

here = Path(__file__).resolve().parent


def patch(ep, arm, swap):
    if arm == "cutprice":
        s = ep.read_text()
        i = s.index(
            "        let spirals = widest > CERTIFIED_WIDTH;",
            s.index("    fn induced_out_scratch_flat_with"),
        )
        ep.write_text(s[:i] + "        let t = std::time::Instant::now();\n" + s[i:])
        swap(
            ep,
            "        if e.tape.failed {",
            """        eprintln!("cuts {ns} {} {} {} {} {steps} {} {}", e.nodes, most, e.a.len(), e.tape.v.len(), spirals, t.elapsed().as_nanos());
        if e.tape.failed {""",
        )
        return
    assert arm in {
        "cutbound",
        "cutholes",
        "cutboth",
        "cutmerge",
        "cutguard",
        "cutblend",
    }
    text = ep.read_text()
    bound = arm != "cutholes"
    condition = "L::STRIDE == 4"
    if bound:
        condition += " && e.a.len() >= 65536 && e.nodes <= 16384"
    if arm == "cutbound":
        # Reuse the exact scalar implementation. Its new accessors differ only
        # by applying the constant mask. Enter with both dimensions checked.
        start = text.index("struct FlatSliceElim")
        body = text[start:].replace("FlatSliceElim", "StaticElim")
        body = body.replace(
            "id as usize * L::STRIDE", "(id as usize & 16383) * L::STRIDE"
        )
        body = body.replace(
            "let (mut left, mut taken)",
            "assert!(self.a.len() >= 65536 && self.nodes <= 16384);\n        let (mut left, mut taken)",
        )
        links = (ep.parent.parent / "endpoint.rs").read_text()
        links = links[
            links.index("impl Links for Narrow") : links.index("impl Links for Wide")
        ]
        links = links.replace("for Narrow", "for Static").replace(
            "id as usize * 4", "(id as usize & 16383) * 4"
        )
        text += "\nstruct Static;\n" + links + body
        work = """let mut bounded = StaticElim::<Static> {
                a: e.a, tape: e.tape, nodes: e.nodes, _links: std::marker::PhantomData,
            };
            bounded.eliminate::<false>(&mut remaining,&mut steps);
            e.tape = bounded.tape;"""
    else:
        text += "\n" + (here / "links.rs").read_text()
        work = f"steps = e.holes::<{str(bound).lower()}, {str(arm in ('cutmerge', 'cutblend')).lower()}>(remaining);"
    if arm in ("cutguard", "cutblend"):
        text = text.replace(
            "self.tape.put(a[i + 3], a[j + 3])", "self.tape.guarded(a[i + 3], a[j + 3])"
        )
        text += "\nimpl FlatSlice<'_> {\n" + (here / "guarded.rs").read_text() + "}\n"
    key = "        } else {\n            e.eliminate::<false>(&mut remaining, &mut steps);"
    i = text.index(key, text.index("    fn induced_out_scratch_flat_with"))
    ep.write_text(
        text[:i]
        + "        } else if "
        + condition
        + " {\n            "
        + work
        + "\n"
        + text[i:]
    )
