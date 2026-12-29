"""Identical disposable release trees for the exploratory check. Read only the checked out pin."""

import hashlib
import importlib.util
from pathlib import Path
import subprocess as sp
import sys
import types

HERE = Path(__file__).resolve().parent
P = HERE.parent
ROOT = P.parents[2]
D = ROOT / "research/composition-probes/fallback-page-links"
G = ROOT / "research/permutation-constructor-probes/lf16-boundary-carry"
EXPECTED = {
    # Per-file hashes of the identical local unclocked and verification sources.
    "base": {
        "src/bwt.rs": "dbe33f1ca16b4d37a1170ff4b40151f21439f473861e617fedf6c82435dc061d",
        "src/runs.rs": "5a29ab61bddc41f5e3eac55e11c646c416f456524780c85d2180ac12c19aa53b",
        "examples/links.rs": "e6b31da2bff4944c378ffd9e7a027ce9a1b0edcd87ed375da8e3dff687a5bfa9",
        "examples/links_errors.rs": "9e42edd7a17ca2c96a71958a7b69b4b882fa73419302b5ca48eb09a0a249df8f",
    },
    "strip": {
        "src/bwt.rs": "9f91818dec3fb2a9bfe9f229307035db3c267bb76e92eba28bfead23aca0ce43",
        "src/runs.rs": "6cf9e2717fbc868635470d467c6f25d66fc9b9dff8c20e424e0a4c1d8e9a0c13",
        "examples/links.rs": "e6b31da2bff4944c378ffd9e7a027ce9a1b0edcd87ed375da8e3dff687a5bfa9",
        "examples/links_errors.rs": "9e42edd7a17ca2c96a71958a7b69b4b882fa73419302b5ca48eb09a0a249df8f",
        "src/bwt/forward.rs": "7399263f24b46fa5c3fabf2690d7e558f4019d640c6f892b0b54b3538e53502e",
    },
    "strip-check": {
        "src/bwt.rs": "d7bf6f377f0cfb57c08e1793fdb0be864a0b54efd43e2f684de2e3b3cb3bfd7e",
        "src/runs.rs": "6cf9e2717fbc868635470d467c6f25d66fc9b9dff8c20e424e0a4c1d8e9a0c13",
        "examples/links.rs": "e6b31da2bff4944c378ffd9e7a027ce9a1b0edcd87ed375da8e3dff687a5bfa9",
        "examples/links_errors.rs": "9e42edd7a17ca2c96a71958a7b69b4b882fa73419302b5ca48eb09a0a249df8f",
        "src/bwt/forward.rs": "7399263f24b46fa5c3fabf2690d7e558f4019d640c6f892b0b54b3538e53502e",
    },
}


def module(name, path):
    """Load a merged helper from the current checkout."""
    spec = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(m)
    return m


def bind():
    """Load the two merged drivers rather than relying on PR refs being available on the host."""
    build = module("release_driver", G / "build.py")
    build.BASE = "HEAD"
    build.harness = lambda f: (D / f).read_text()
    oracle = types.ModuleType("oracle")
    oracle.driver = build
    oracle.once = build.once
    oracle.stock = build.edit
    sys.modules["oracle"] = oracle
    overlay = module("paid", P / "paid.py").overlay

    def edit(dest, kind, mode):
        # The workstation's offline container includes Git but might lack GNU patch.
        # The only difference between relay and strip is this one Rust file.
        if kind == "strip":
            overlay(dest, "relay", mode)
            sp.run(
                ["git", "apply", "--no-index", P / "strip.patch"],
                cwd=dest / "src/bwt",
                check=True,
            )
        else:
            overlay(dest, kind, mode)

    build.edit = edit
    return build


def compile_pair(s, helper):
    """Require exactly the VM caller and sources for both clocks and the route checker."""
    for f, h in helper.PINS.items():
        helper.require(helper.capture("git", "rev-parse", "HEAD:" + f) == h, "different input " + f)
    build = bind()
    reports = []
    for arm in ["base", "strip", "strip-check"]:
        build.build(s, arm)
        dest = s / ("copy-" + arm)
        for rel, sha in EXPECTED[arm].items():
            observed = hashlib.sha256((dest / rel).read_bytes()).hexdigest()
            helper.require(observed == sha, "different file " + arm + "/" + rel)
            print(observed, arm, rel)
        if arm != "strip-check":
            # codegen.py reads its arguments from sys.argv and inspects objdump's output.
            code = build.once(
                build.harness("codegen.py"), "bwt::(laps|paired)::", "bwt::(legacy|forward)::"
            )
            report = helper.capture(sys.executable, "-c", code, s / arm)
            for token in (
                "fill_avx2_trusted>",
                "room_segments::<32, 1, true>",
                "prefetcht0",
                "vpbroadcastd",
                "vpaddd",
            ):
                helper.require(token in report, arm + " lacks " + token)
            for token in ("::forward::steps>", "::forward::Forward>::scatter>"):
                helper.require((token in report) == (arm == "strip"), "unexpected " + token)
            reports.append(report)
    return "\n".join(reports) + "\n"
