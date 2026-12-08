#!/usr/bin/env python3
"""Independent immutable-blob audit for labelled-band-composition and sparse-labelled-coordinates."""

import ast
import hashlib
import itertools
import json
import math
import random
import subprocess
import sys
import tempfile
from pathlib import Path

FULL_COMMIT = "e65e4e380a4bf117c83b12cee10cd318974b5b4e"
SPARSE_COMMIT = "12587e49021bb4550e947aad71bf5a3a915f3125"

FULL_REG_PRESQUASH = "8b4b1a8ba5cc5498133d7835c059da424f53bdc4"
FULL_IMPL_PRESQUASH = "ed534f89751f8ed7465f7d681dfaf311fa8f1c2e"
SPARSE_REG_PRESQUASH = "ff07c14b981a55f0678107a54a1e72814951e370"
SPARSE_IMPL_PRESQUASH = "ca46c312fb8babc47df7ad9ccfcfcb87a01c4e67"

FULL_DIR = "research/permutation-product-probes/labelled-band-composition"
SPARSE_DIR = "research/permutation-product-probes/sparse-labelled-coordinates"

EXPECTED_FULL_JSON_SHA = "a272dc26e81bc7b95f1ab67fa54f9b99c45b6f4e3e23780d7a575dce61dd17ef"
EXPECTED_SPARSE_JSON_SHA = "93e90848a0b4c52b0ec02c4ea17189032b6a4fe01c42ed842ef9f17038228351"


def git_bytes(*args):
    return subprocess.check_output(["git", *args])


def git_ok(*args):
    return subprocess.run(
        ["git", *args], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    ).returncode == 0


def blob(commit, path):
    return git_bytes("show", f"{commit}:{path}")


def sha256_hex(data):
    return hashlib.sha256(data).hexdigest()


def run_blob_script(script_bytes):
    with tempfile.TemporaryDirectory() as tmp:
        script_path = Path(tmp) / "check.py"
        script_path.write_bytes(script_bytes)
        return subprocess.check_output([sys.executable, str(script_path)])


def load_module_from_bytes(name, script_bytes):
    namespace = {"__name__": name}
    exec(compile(script_bytes, name, "exec"), namespace)
    return namespace


def assert_no_range_loops_in_ops(script_bytes, op_names):
    tree = ast.parse(script_bytes)
    found = {}
    for node in ast.walk(tree):
        if isinstance(node, ast.FunctionDef) and node.name in op_names:
            range_calls = []
            for child in ast.walk(node):
                if (
                    isinstance(child, ast.Call)
                    and isinstance(child.func, ast.Name)
                    and child.func.id == "range"
                ):
                    range_calls.append(child.lineno)
            found[node.name] = range_calls
    for op in op_names:
        assert op in found, f"missing function {op}"
        assert not found[op], f"{op} calls range() at lines {found[op]}"
    return sorted(found)


def power_by_squaring(mod, base, k, n, words):
    """Independent binary-exponentiation parenthesisation of compose()."""
    acc = [mod["Band"](0, n, 0, 0)]
    cur = base
    e = k
    while e > 0:
        if e & 1:
            acc = mod["compose"](acc, cur, n, words)
        e >>= 1
        if e > 0:
            cur = mod["compose"](cur, cur, n, words)
    return acc


def verify_full_domain_extensions(mod):
    # 1. Exact cut identity B_raw = B_p + B_q - 1 - c across exhaustive n=1..4
    #    (producer's check.py only asserted <= min(n, B_p + B_q - 1)).
    exact_pairs = 0
    for n in range(1, 5):
        perms = list(itertools.permutations(range(n)))
        labels = list(itertools.product((b"\x00", b"\x01"), repeat=n))
        for p, q in itertools.product(perms, repeat=2):
            for left, right in itertools.product(labels, repeat=2):
                words = mod["Words"]()
                first = mod["from_rows"](p, left, words)
                second = mod["from_rows"](q, right, words)
                out = mod["compose"](first, second, n, words)
                img_cuts = {b.lo + b.delta for b in first} - {0}
                src_cuts = {b.lo for b in second} - {0}
                shared = len(img_cuts & src_cuts)
                assert len(out) == len(first) + len(second) - 1 - shared
                exact_pairs += 1
    assert exact_pairs == 149828

    # 2. Binary-exponentiation parenthesisation on rotation family n=2..32, k=0..2n
    #    and 100 seeded multibyte cases: same outputs/words/cycles and canonical bound.
    squaring_queries = 0
    for n in range(2, 33):
        p = [(x + 1) % n for x in range(n)]
        lbl = [b"\x00"] * (n - 1) + [b"\x01"]
        ctrl = [b"\x00"] * n
        for k in range(2 * n + 1):
            w1, w2 = mod["Words"](), mod["Words"]()
            b1 = mod["from_rows"](p, lbl, w1)
            b2 = mod["from_rows"](p, ctrl, w2)
            r1 = power_by_squaring(mod, b1, k, n, w1)
            r2 = power_by_squaring(mod, b2, k, n, w2)
            assert len(r1) <= min(n, 1 + k * (len(b1) - 1))
            assert len(r2) <= min(n, 1 + k * (len(b2) - 1))
            p1, l1 = mod["rows"](r1, w1)
            p2, l2 = mod["rows"](r2, w2)
            expected_p = [(x + k) % n for x in range(n)]
            assert p1 == expected_p and p2 == expected_p
            assert mod["canonical_count"](p1, l1) == min(n, k + 1)
            assert mod["canonical_count"](p2, l2) == (1 if k % n == 0 else 2)
            squaring_queries += 2

    # 3. Structural vs semantic DAG ID check under associative reparenthesisation.
    w = mod["Words"]()
    wa, wb, wc = w.intern(b"a"), w.intern(b"b"), w.intern(b"c")
    left_assoc = w.concat(w.concat(wa, wb), wc)
    right_assoc = w.concat(wa, w.concat(wb, wc))
    assert left_assoc != right_assoc
    assert w.expand(left_assoc) == w.expand(right_assoc) == b"abc"

    return exact_pairs, squaring_queries


def verify_sparse_extensions(mod):
    # Constructive family attaining B_lift = B + 2(a - 1) = 2a semantically for all a = 2..6
    # with uniform all-zero labels and B = 2 rank bands.
    attained = []
    for a in range(2, 7):
        intervals = [(3 * j, 3 * j + 2) for j in range(a)]
        n = 3 * a - 1
        coords = [x for lo, hi in intervals for x in range(lo, hi)]
        dom = mod["Domain"](n, intervals)
        m = dom.m
        assert m == 2 * a
        p_rank = [(r + 1) % m for r in range(m)]
        labels = [b"\x00"] * m
        words = mod["Words"]()
        compact = mod["from_rows"](range(m), p_rank, labels, words)
        original = mod["from_rows"](coords, [coords[y] for y in p_rank], labels, words)
        lifted = mod["lift"](compact, dom, words)
        assert len(compact) == 2
        assert len(lifted) == len(original) == len(compact) + 2 * (a - 1) == 2 * a
        assert mod["rows"](lifted, words) == mod["rows"](original, words)
        attained.append({"a": a, "n": n, "m": m, "B_rank": len(compact), "B_lift": len(lifted)})

    # Multibyte non-binary composition + adapter round-trip spot check (200 seeded cases).
    rng = random.Random(2026120102)
    multibyte_cases = 0
    alphabet = (b"", b"\x00", b"\xff", b"ab", b"xyz", b"\x01\x02\x03\x04")
    for _ in range(200):
        n = rng.randrange(2, 49)
        coords, dom = mod["fixture"](n, rng.randrange(1, 1 << n))
        p, q = list(range(dom.m)), list(range(dom.m))
        rng.shuffle(p)
        rng.shuffle(q)
        left = [rng.choice(alphabet) for _ in p]
        right = [rng.choice(alphabet) for _ in q]
        mod["check_adapter"](coords, dom, p, left)
        mod["check_pair"](coords, dom, p, q, left, right)
        multibyte_cases += 1

    return attained, multibyte_cases


def check_presquash_provenance(reg_sha, impl_sha, trunk_sha, base_dir):
    if not (git_ok("cat-file", "-e", f"{reg_sha}^{{commit}}")
            and git_ok("cat-file", "-e", f"{impl_sha}^{{commit}}")):
        return "preservation-branch-not-fetched"
    assert git_ok("merge-base", "--is-ancestor", reg_sha, impl_sha)
    assert blob(reg_sha, f"{base_dir}/registration.md") == blob(trunk_sha, f"{base_dir}/registration.md")
    assert blob(impl_sha, f"{base_dir}/check.py") == blob(trunk_sha, f"{base_dir}/check.py")
    assert blob(impl_sha, f"{base_dir}/data/finite.json") == blob(trunk_sha, f"{base_dir}/data/finite.json")
    return "verified-reg-precedes-impl-and-matches-trunk-blobs"


def main():
    full_reg = blob(FULL_COMMIT, f"{FULL_DIR}/registration.md")
    full_script = blob(FULL_COMMIT, f"{FULL_DIR}/check.py")
    full_json_raw = blob(FULL_COMMIT, f"{FULL_DIR}/data/finite.json")
    assert sha256_hex(full_json_raw) == EXPECTED_FULL_JSON_SHA

    sparse_reg = blob(SPARSE_COMMIT, f"{SPARSE_DIR}/registration.md")
    sparse_script = blob(SPARSE_COMMIT, f"{SPARSE_DIR}/check.py")
    sparse_json_raw = blob(SPARSE_COMMIT, f"{SPARSE_DIR}/data/finite.json")
    assert sha256_hex(sparse_json_raw) == EXPECTED_SPARSE_JSON_SHA

    # Re-execute both immutable scripts and confirm byte-for-byte identical outputs.
    full_repro = run_blob_script(full_script)
    assert sha256_hex(full_repro) == EXPECTED_FULL_JSON_SHA
    sparse_repro = run_blob_script(sparse_script)
    assert sha256_hex(sparse_repro) == EXPECTED_SPARSE_JSON_SHA

    full_data = json.loads(full_json_raw)
    sparse_data = json.loads(sparse_json_raw)

    # Verify all receipt summary totals arithmetically.
    assert sum(full_data["composition_by_n"].values()) == 149828
    assert sum(full_data["power_inputs_by_n"].values()) == 4282
    assert full_data["power_queries"] == 46078
    assert full_data["rotation_queries"] == 8442
    assert full_data["seeded_cases"] == 1000
    assert full_data["invalid_rejections"] == 9
    assert full_data["failures"] == 0

    assert sum(sparse_data["adapter_cases_by_n"].values()) == 7054
    assert sum(sparse_data["composition_cases_by_n"].values()) == 159656
    assert sparse_data["seeded_cases"] == 1000
    assert sparse_data["invalid_cases_rejected"] == 15
    assert sparse_data["failures"] == 0
    assert sparse_data["tight_witness"] == {
        "coordinates": [0, 1, 2, 4],
        "labels_hex": ["30", "30", "30", "30"],
        "n": 5,
        "original_bands": 4,
        "rank_bands": 2,
        "rank_permutation": [2, 3, 0, 1],
    }

    # Static AST audit: band-only operations never call range().
    full_ops = assert_no_range_loops_in_ops(full_script, ("validate", "compose"))
    sparse_ops = assert_no_range_loops_in_ops(
        sparse_script, ("validate", "compose", "compress", "lift")
    )

    # Independent mathematical extensions.
    full_mod = load_module_from_bytes("full_probe", full_script)
    sparse_mod = load_module_from_bytes("sparse_probe", sparse_script)
    exact_pairs, squaring_queries = verify_full_domain_extensions(full_mod)
    attained, multibyte_cases = verify_sparse_extensions(sparse_mod)

    full_prov = check_presquash_provenance(
        FULL_REG_PRESQUASH, FULL_IMPL_PRESQUASH, FULL_COMMIT, FULL_DIR
    )
    sparse_prov = check_presquash_provenance(
        SPARSE_REG_PRESQUASH, SPARSE_IMPL_PRESQUASH, SPARSE_COMMIT, SPARSE_DIR
    )

    report = {
        "full_domain": {
            "trunk_commit": FULL_COMMIT,
            "registration_sha256": sha256_hex(full_reg),
            "check_py_sha256": sha256_hex(full_script),
            "finite_json_sha256": sha256_hex(full_json_raw),
            "reproduced_exact_sha256": True,
            "presquash_provenance": full_prov,
            "band_only_ops_no_range": full_ops,
            "independent_exact_cut_identity_pairs": exact_pairs,
            "independent_squaring_rotation_queries": squaring_queries,
            "dag_structural_vs_semantic_distinction_verified": True,
        },
        "sparse_coordinates": {
            "trunk_commit": SPARSE_COMMIT,
            "registration_sha256": sha256_hex(sparse_reg),
            "check_py_sha256": sha256_hex(sparse_script),
            "finite_json_sha256": sha256_hex(sparse_json_raw),
            "reproduced_exact_sha256": True,
            "presquash_provenance": sparse_prov,
            "band_only_ops_no_range": sparse_ops,
            "independent_general_a_tight_lift_family": attained,
            "independent_multibyte_seeded_cases": multibyte_cases,
        },
        "failures": 0,
    }
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
