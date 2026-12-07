#!/usr/bin/env python3
"""Cold audit of the top_3gram_flat_c32_1lane constructor receipts merged after #2248.

For each receipt: every manifest digest against the committed files; the frozen registration's
SHA-256 at its registration commit (where the receipt states one); and that the registration
commit is an ancestor of the measured implementation commit (registered before measurement).
Writes summary.json beside this script. Standard library and git only. v4's frozen commits are
squash-merged branch commits: run `git fetch origin ed07ed0ed2a3 083eac9aaaa2` (full SHAs below) first.
"""

import hashlib, json, pathlib, subprocess, sys

REPO = pathlib.Path(__file__).resolve().parents[3]
P = "research/permutation-constructor-probes/"
RECEIPTS = [
    # name, manifest, registration (commit, path, stated sha256 or prefix), implementation commit
    (
        "v3_level_bwt",
        P + "top3gram-flat-c32/data/v3/MANIFEST.sha256",
        ("d66a66b9d19d773f3d2965944e3a53cce1d0b17a", P + "top3gram-flat-c32/protocol-v3.md", None),
        "6a9baecae4279d96f62a5f4dc96fc42b93324bd0",
    ),
    (
        "v4_endpoint_induction",
        P + "top3gram-flat-c32/data/v4/MANIFEST.sha256",
        (
            "ed07ed0ed2a33ec60bb4b5bcda672833f26533bd",
            P + "top3gram-flat-c32/protocol-v4-induction.md",
            "943a6c5a6d883be7f14efb7b36c005c4849839399693608a8c22e519d0cecbd5",
        ),
        "083eac9aaaa2cd73bd458c41ec2cb209e15284d5",
    ),
    (
        "v5_l2_hybrid_induction",
        P + "top3gram-l2-hybrid-induction/data/MANIFEST.sha256",
        (
            "2aca52e7a8d3e699c51ff60641eda1a86e8f3a2c",
            P + "top3gram-l2-hybrid-induction/registration.md",
            "6c5299412eec35493dc098592fbcba3eedd832c202f32c9c59ed28c6671cfad9",
        ),
        "f6da5c2c6bb8526b6fb5698d425bb4ad9bfb6374",
    ),
    (
        "v5_multisentinel_induction",
        P + "top3gram-multisentinel-induction/data/MANIFEST.sha256",
        (
            "ba08a86130741063a146571f15eca0f3587a9d7a",
            P + "top3gram-multisentinel-induction/registration.md",
            "c791569cc894efeb736a9c2ddde64cc278cd37ad72a1f7b7a689571237ec21d6",
        ),
        "6902dfe1ab60697e51faa226425c7a1da7bb222d",
    ),
    (
        "v5_open_contracted",
        P + "open-contracted-top3gram/data/MANIFEST.sha256",
        (
            "96257912c40f66a0c729644b1fe9664c648ee2cb",
            P + "open-contracted-top3gram/protocol.md",
            "da0b927727fdb10eda54af99492b4620a7bf99e9df36faf0464c94c049c7c572",
        ),
        "a2338e00fde8c5a2440ca3eed8a7d5506ff2fd2c",
    ),
    (
        "anytime_endpoint_induction",
        P + "anytime-endpoint-induction/data/MANIFEST.sha256",
        (
            "d1243dfebe6c2de7a824e57ee90e911070f663fd",
            P + "anytime-endpoint-induction/protocol.md",
            "799cd73dc8d4ca631f99b0f91c8ccd9109714ac16c495e6c3a2736ef5507bf91",
        ),
        "a7edd071a607ce599b00145756953fa3ad877a9b",
    ),
    (
        "derived_column_rle_constructor",
        P + "derived-column-rle-constructor/data/SHA256SUMS",
        (
            "67ae547594a884646056fa8f235edafeee2ec235",
            P + "derived-column-rle-constructor/registration.md",
            "4d7fa8ea",
        ),
        None,
    ),
    (
        "derived_column_wavefront_constructor",
        P + "derived-column-wavefront-constructor/data/SHA256SUMS",
        (
            "e652738444eafdfeb5b76d8053c7fe060e459686",
            P + "derived-column-wavefront-constructor/registration.md",
            "664d0cc3",
        ),
        None,
    ),
]


def git(*a):
    """Run git in the repository; return (exit code, stdout bytes)."""
    r = subprocess.run(["git", "-C", str(REPO), *a], capture_output=True)
    return r.returncode, r.stdout


def check_manifest(path):
    """Count manifest entries whose committed file matches its digest."""
    base = (REPO / path).parent
    ok, bad, missing = 0, [], []
    for line in (REPO / path).read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        digest, name = line.split(None, 1)
        name = name.lstrip("*").strip()
        f = (base / name).resolve()
        if not f.is_file():
            missing.append(name)
            continue
        if hashlib.sha256(f.read_bytes()).hexdigest() == digest:
            ok += 1
        else:
            bad.append(name)
    return {"ok": ok, "mismatch": bad, "missing": missing}


def main():
    """Audit every receipt, print one line each and write summary.json."""
    out, failed = {}, False
    for name, manifest, (rc_commit, rc_path, stated), impl in RECEIPTS:
        r = {"manifest": check_manifest(manifest)}
        rc, blob = git("show", f"{rc_commit}:{rc_path}")
        if rc:
            r["registration"] = {"error": "not found at commit"}
        else:
            d = hashlib.sha256(blob).hexdigest()
            r["registration"] = {
                "sha256": d,
                "stated": stated,
                "match": None if stated is None else d.startswith(stated),
            }
        if impl:
            r["registered_before_impl"] = (
                git("merge-base", "--is-ancestor", rc_commit, impl)[0] == 0
            )
        m = r["manifest"]
        r["pass"] = (
            not m["mismatch"]
            and not m["missing"]
            and m["ok"] > 0
            and r["registration"].get("match") is not False
            and "error" not in r["registration"]
            and r.get("registered_before_impl", True)
        )
        failed |= not r["pass"]
        out[name] = r
        print(
            f"{name}: {'PASS' if r['pass'] else 'FAIL'} manifest {m['ok']} ok, "
            f"{len(m['mismatch'])} mismatch, {len(m['missing'])} missing; "
            f"registration {r['registration'].get('match', r['registration'].get('error'))}; "
            f"before-impl {r.get('registered_before_impl')}"
        )
    (pathlib.Path(__file__).parent / "summary.json").write_text(
        json.dumps(out, indent=1, sort_keys=True) + "\n"
    )
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
