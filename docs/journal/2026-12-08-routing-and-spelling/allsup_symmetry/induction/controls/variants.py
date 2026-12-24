"""Apply each independent experiment only to a scratch copy."""

import hashlib


def changes(s):
    assert (
        hashlib.sha256(s.encode()).hexdigest()
        == "af11a800214aedc95892e0c90e84cdcd156dbfd1b3f3312bd31015125206bdfc"
    )

    def edit(a, b):
        assert s.count(a) == 1
        return s.replace(a, b)

    variants = {
        "stock": s,
        "cast": edit(
            "*w = (*w & 0xFFFF_0000) | to;", "*w = (*w & 0xFFFF_0000) | u32::from(to as u16);"
        ),
        "fresh": edit(
            "L::set_prev(self.a, id, side, *tail);",
            """if L::STRIDE == 4 {
            self.a[id as usize * 4 + side] = *tail;
        } else { L::set_prev(self.a, id, side, *tail); }""",
        ),
        "wide": edit(
            "let wide = Self::nodes_most(ns) > NARROW_NODES;",
            "let wide = Self::nodes_most(ns) > NARROW_NODES || ns > 0;",
        ),
    }
    # Give bounds checks the whole node as their unit. Same layout and links.
    n = s[s.index("impl Links for Narrow {") : s.index("impl Links for Wide {")]
    z = n.replace(
        "&mut a[id as usize * 4 + side]", "&mut a.as_chunks_mut::<4>().0[id as usize][side]"
    )
    z = z.replace("a[id as usize * 4 + side]", "a.as_chunks::<4>().0[id as usize][side]")
    assert z.count("as_chunks") == 4
    u = edit(n, z)
    for offset in (1, 2):
        expr = f"self.a[id as usize * L::STRIDE + L::STRIDE - {offset}]"
        slot = 4 - offset
        assert u.count(expr) == 2
        u = u.replace(
            expr + " = w;",
            f"""if L::STRIDE == 4 {{
            self.a.as_chunks_mut::<4>().0[id as usize][{slot}] = w;
        }} else {{ {expr} = w; }}""",
        )
        u = u.replace(
            expr + "\n",
            f"""if L::STRIDE == 4 {{
            self.a.as_chunks::<4>().0[id as usize][{slot}]
        }} else {{ {expr} }}
""",
        )
    variants["node"] = u
    from pathlib import Path

    helper = (Path(__file__).resolve().parent / "strict.inc").read_text()
    needle = "    /// The elimination's steps until"
    branch = "            if SPIRALS && x != y {"
    assert s.count(needle) == 1 and s.count(branch) == 2
    variants["strict"] = s.replace(needle, helper + needle).replace(
        branch,
        """            if !SPIRALS && L::STRIDE == 4 && x != y && aw != bw {
                if aw < bw {
                    self.rotate_strict::<0>(y,bw,x,aw,&mut left,&mut taken);
                } else {
                    self.rotate_strict::<1>(x,aw,y,bw,&mut left,&mut taken);
                }
                continue;
            }
"""
        + branch,
        1,
    )
    return variants
