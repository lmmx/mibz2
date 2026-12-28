"""Optional CPython 3.14+ capture from a clean, pinned Wend source checkout."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

from ground import require
from .subject import HERE, PIN, MIRRORS, POOL, PROBES


def capture(root):
    def git(*args):
        return subprocess.check_output(["git", "-C", root, *args], text=True).strip()

    require(git("rev-parse", "HEAD") == PIN and not git("status", "--porcelain", "--", "src"),
            "need clean pinned Wend sources")
    sys.path.insert(0, str(root / "src"))
    from string.templatelib import Interpolation, Template
    import wend
    from wend import Param, T, relate

    require(Path(wend.__file__).resolve().is_relative_to(root / "src"), "wrong import")
    observations = {}

    def run(a, b, shared, left, right):
        item = {"left": [str(a.render(x)) for x in left],
                "right": [str(b.render(y)) for y in right]}
        for thorough in (False, True):
            r = relate(a, b, shared=shared, thorough=thorough)
            witnesses = []
            for e in r.examples:
                if e.how != "same":
                    continue
                x, y = e.a_bindings, e.b_bindings
                require(not shared or all(x[k] == y[k] for k in x.keys() & y.keys()),
                        "inconsistent shared assignment")
                require(a.render(x) == e.a_path == e.b_path == b.render(y),
                        "witness failed replay")
                witnesses.append([left.index(x), right.index(y)])
            require(r.same != "sometimes" or witnesses, "missing example")
            item["thorough" if thorough else "default"] = {
                "same": r.same, "examples": witnesses}
        return item

    for q in POOL + MIRRORS + PROBES:
        red, blue = q.values[::-1] if q.form == "mirror" else q.values

        def param(name):
            return Param(name, type=str, choices={red, blue})

        p = param("x")
        other = p if q.link == "reuse" else param(q.right)
        a = T(Template(Interpolation(p, "p"), "-" + red))
        slot = Interpolation(other, "other")
        if q.form == "copy":
            b = T(Template(slot, "-" + red))
        else:
            b = T(Template((red if q.form == "aligned" else blue) + "-", slot))
        observations[q.key] = run(a, b, q.shared, [{"x": v} for v in q.values],
                                  [{q.right: v} for v in q.values])

    p = Param("x", type=str, choices={"red", "blue"})
    a = T(Template(Interpolation(p, "p"), "-", Interpolation(p, "p")))
    b = T(Template("red-blue"))
    for mode in ("shared", "independent"):
        observations["repeat/" + mode] = run(a, b, mode == "shared",
                                              [{"x": "red"}, {"x": "blue"}], [{}])
    return {"commit": PIN, "observations": observations}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--write", action="store_true", help="replace the reference observation")
    args = parser.parse_args()
    data = capture(args.source.resolve())
    saved = HERE / "wend.json"
    content = json.dumps(data, indent=2, sort_keys=True) + "\n"
    if args.write:
        saved.write_bytes(content.encode())
    else:
        require(saved.read_bytes() == content.encode(), "different observations")
    print(len(data["observations"]), "pairs checked at both settings, equality examples replayed")
