#!/usr/bin/env python3
"""Pinned ab front-end. Add compiled-arm facts to each archived environment."""

import sys

sys.dont_write_bytecode = True

import json
import os
import subprocess
from pathlib import Path

from assemble import REPO, digest, read
from cache import executable, join
from parity import require
from roles import FROZEN, LABELS, OUTPUTS, X4_OUTPUT, check_role


def environment(base, pin, frozen):
    # The cooperative runner retains the environment with every batch but
    # projects raw child JSON to a small schema. Attach the actual compiled
    # executable identities and disassembly to env, before settle and warmup.
    records = {}
    for label in LABELS:
        directory = executable(base, label, frozen)
        rec = json.loads((directory / "parity.json").read_bytes())
        check_role(label, rec, frozen)
        records[label] = rec
    joined = join(base)
    program = base / "plain-D/ab"
    info = json.loads(subprocess.check_output([program, "env", "--facts"]))
    require("sq_builds" not in info, "ambiguous ab facts")
    info["sq_builds"] = dict(pin=pin, joined=digest(joined), arms=records)
    return info


def preflight(base, frozen, args):
    # One registered x4 identity check on each compiled arm per batch,
    # before ab settle. No times from these checks enter the sample grid.
    joined = join(base)
    env = dict(os.environ, AB_SHA256="1", AB_MACHINE_STATE="1")
    checks = {}
    for label in LABELS:
        folder = executable(base, label, frozen)
        program = folder / "ab"
        out = subprocess.check_output([program, "child", "mibz2-whole", "10", joined], env=env)
        check = json.loads(out)
        require(check["sha256"] == X4_OUTPUT and not check["err"], "wrong x4 SHA or error")
        require((check["out"], check["hash"]) == OUTPUTS["wikidata-x4"], "bad x4 identity")
        # The counter includes read and verification. It cannot be used as
        # an API time. Keep denials and multiplexing visible.
        fields = (
            "out",
            "hash",
            "sha256",
            "instructions",
            "perf_scope",
            "perf_times_ns",
            "perf_multiplexed",
            "perf_ctl_errors",
            "perf_why",
        )
        checks[label] = {k: check.get(k) for k in fields}
        checks[label]["executable"] = digest(program)
    settled = json.loads(subprocess.check_output([base / "plain-D/ab", *args]))
    require("sq_checks" not in settled, "ambiguous settle facts")
    return {**settled, "sq_checks": checks}


def main(args):
    pin = read("git", "rev-parse", "HEAD")
    require(Path.cwd().resolve() == REPO, "must run from the registered checkout")
    frozen = json.loads(FROZEN.read_bytes())
    base = REPO / "target/sq-i9" / pin
    if args == ["env", "--facts"]:
        facts = environment(base, pin, frozen)
        require(read("git", "rev-parse", "HEAD") == pin, "changed checkout")
        print(json.dumps(facts, separators=(",", ":")))
        return
    if args and args[0] == "settle":
        print(json.dumps(preflight(base, frozen, args), separators=(",", ":")))
        return
    require(args and args[0] in ("run", "validate"), "unexpected subcommand")
    dest = executable(base, "plain-D", frozen)
    # Preserve every argv element for the release ab parser, order,
    # settle gate and prespin. No reading or rewriting the measured grid.
    os.execv(dest / "ab", [str(dest / "ab"), *args])


if __name__ == "__main__":
    main(sys.argv[1:])
