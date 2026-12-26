"""Extract and validate the actual ab binary before allowing a measured child."""

from __future__ import annotations

import base64
import hashlib
import json
import re
import subprocess
import zlib
from pathlib import Path

from assemble import BASE, FLAGS, NAMES, RUST, digest, env
from direct_producer import inspect as producer
from direct_routes import products
from machine import lines
from routes import crc_cycles, route
from wire_routes import paths


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def symbols(exe):
    table = subprocess.check_output(["objdump", "-tC", str(exe)], text=True)
    for row in table.splitlines():
        fields = row.split(maxsplit=5)
        if len(fields) == 6 and fields[2] == "F" and fields[3] == ".text":
            yield fields[5], int(fields[0], 16), int(fields[4], 16)


def get(exe, name):
    # Do not use text from an identically named helper in another crate.
    hits = [
        (n, pc, size)
        for n, pc, size in symbols(exe)
        if "mibz2::" in n and n.replace(">::", "::").endswith(name)
    ]
    require(len(hits) == 1, (name, hits))
    long_name, start, size = hits[0]
    asm = subprocess.check_output(
        [
            "objdump",
            "-dC",
            "--no-show-raw-insn",
            "-Mintel",
            f"--start-address={start}",
            f"--stop-address={start + size}",
            str(exe),
        ],
        text=True,
    )
    code = lines(asm)
    require(code and code[0][0] == start, name)
    return code


def extract(exe, meta):
    trial = meta["arm"] == "trial"
    name = "settled::group::page" if trial else "spell_inline_long_avx2"
    f = get(exe, name)
    fold = (
        "settled::fold::vector_fold::four"
        if trial
        else ("crc::clmul_update" if meta["arm"] == "plain" else "crc::update_with")
    )
    c = get(exe, fold)
    crcs = crc_cycles(c)
    require(crcs, fold)
    cold = [op.split(" <")[0] for _, op in f if op.startswith("call") and "memcpy" in op]
    if trial:
        visited = paths(f)
        spelling = {"short": visited[(8, 0, 0, 0)], "head": visited[(0, 4, 0, 0)]}
        for k in range(1, 5):
            spelling["more" + str(k)] = visited[(0, 4 + 2 * k, 2, 0)]
        kernels = [get(exe, "sq_moment::compute::<false>")]
        if meta["design"][1] == "I":
            kernels.append(get(exe, "sq_moment::compute::<true>"))
        seeds = [v for k in kernels for v in products(k)]
    else:
        spelling = {
            "short": route(f, (1, 1, 0, 0, 0, 0)),
            "head": route(f, (1, 0, 4, 0, 0, 0)),
            "small": route(f, (1, 4, 0, 0, 0, 0)),
            "more1": route(f, (1, 0, 6, 0, 0, 0)),
        }
        seeds = []
    require(all(spelling.values()), ("copy cycle", name))
    # The plain reference is context only. Price both static builds,
    # including the code that makes the new dictionary.
    seal = (
        {}
        if meta["arm"] == "plain"
        else producer(exe, meta["design"] if trial else "control")["paths"]
    )
    facts = dict(
        spelling=spelling,
        crc=crcs,
        seed=seeds,
        copy_calls=cold,
        spell_name=name,
        fold_name=fold,
        producer=seal,
    )
    check(meta, facts)
    return facts


def check(m, r):
    arm = m["arm"]
    trial = arm == "trial"
    require(m["layout"] in FLAGS and arm in NAMES, "role")
    require(m["flags"] == env(m["layout"], arm)["RUSTFLAGS"], "ISA flags")
    require(m["base"] == BASE and m["rustc"] == RUST, "pin or compiler")
    require(
        all(re.fullmatch("[0-9a-f]{64}", m[k]) for k in ("executable", "lock", "source")), "digest"
    )
    s = r["spelling"]
    require(not r["copy_calls"], "unexpected memcpy")
    for k in ("short", "head", "more1"):
        require(s[k]["ops"] == len(s[k]["code"]) and not s[k]["calls"], "copy path")
    short = s["short"]
    want = 8 if trial else 1

    def stores(c, reg):
        return sum(
            bool(re.search(r"v?mov\w+ " + reg + r"MMWORD PTR \[(?!rsp)", v)) for v in c["code"]
        )

    require(stores(short, "X") == want and not stores(short, "Y"), "short stores")
    require(stores(s["head"], "Y") == 4 and stores(s["more1"], "Y") == 6, "AVX2 stores")
    require(0 < short["ops"] <= (80 if trial else 14), "wrong short loop")
    if arm != "plain":
        seal = r["producer"]
        fields = {"literal", "short", "swar", "long"}
        if trial and m["design"][1] == "I":
            fields.add("selected")
        require(set(seal) == fields, "seal routes")
        for path in seal.values():
            require(path["ops"] == len(path["code"]) > 0, "seal width")
        for kind in ("short", "swar"):
            require(stores(seal[kind], "X") == 1 + int(trial), "short dictionary stores")
    else:
        require(not r["producer"], "unexpected plain producer")
    require(bool(r["crc"]), "missing CRC loop")
    for c in r["crc"]:
        require(not c["calls"] and c["multiply"] == 8 and c["ops"] == len(c["code"]), "CRC shape")
        ins = c["code"]
        require(
            sum("pclmul" in x for x in ins) == 8 and sum("pshufb" in x for x in ins) == 4,
            "CRC path",
        )
        require(not any("bswap" in x for x in ins), "scalar byte swaps")
        if arm != "plain":
            require(sum("vpclmul" in x for x in ins) == 8, "two-operand product in static arm")
    if trial:
        require(
            "group::page" in r["spell_name"] and "vector_fold" in r["fold_name"], "wrong hot path"
        )
        require(
            len(r["crc"]) >= 2
            and min(c["ops"] for c in r["crc"]) < 40
            and max(c["ops"] for c in r["crc"]) > 40,
            "missing jump",
        )
        require(
            all(
                (
                    s["more" + str(i)]["ops"] > 0
                    and stores(s["more" + str(i)], "Y") == 4 + 2 * i
                    and not s["more" + str(i)]["calls"]
                )
                for i in range(1, 5)
            ),
            "missing continuation",
        )
        require(any(not b["compares"] for b in r["seed"]), "missing final seed")
        require(any(b["compares"] for b in r["seed"]) == (m["design"][1] == "I"), "wrong scan")
        for b in r["seed"]:
            require(
                b["multiply"] == 2 * b["shuffles"] > 0 and b["compares"] == b["movemasks"],
                "seed step",
            )
    else:
        require("spell_inline_long_avx2" in r["spell_name"] and not r["seed"], "wrong stock path")


def signature(r):
    """Layout-specific prices. Link addresses and executable digests may differ."""

    def widths(key):
        return {k: [v["ops"], v["stack"]] for k, v in r[key].items()}

    return dict(
        spelling=widths("spelling"),
        producer=widths("producer"),
        crc=sorted([v["ops"], v["stack"]] for v in r["crc"]),
        seed=sorted([v["per_vector"], v["compares"]] for v in r["seed"]),
    )


def encode(facts):
    raw = json.dumps(facts, sort_keys=True, separators=(",", ":")).encode()
    return dict(
        digest=hashlib.sha256(raw).hexdigest(), asm=base64.b64encode(zlib.compress(raw, 9)).decode()
    )


def decode(meta):
    raw = zlib.decompress(base64.b64decode(meta["asm"], validate=True))
    require(hashlib.sha256(raw).hexdigest() == meta["digest"], "assembly checksum")
    facts = json.loads(raw)
    check(meta, facts)
    return facts


def audit(root):
    meta = json.loads((root / "build.json").read_bytes())
    exe = root / "ab"
    require(meta["executable"] == digest(exe), "changed executable")
    facts = extract(exe, meta)
    result = {**meta, **encode(facts)}
    require(decode(result) == facts, "non-roundtripping machine code")
    (root / "parity.json").write_text(
        json.dumps(result, separators=(",", ":"), sort_keys=True) + "\n"
    )
    return result


if __name__ == "__main__":
    import sys

    for folder in sys.argv[1:]:
        rec = audit(Path(folder))
        facts = decode(rec)
        print(
            folder,
            rec["executable"],
            {k: v["ops"] for k, v in facts["spelling"].items()},
            [v["ops"] for v in facts["crc"]],
            flush=True,
        )
