"""Check pinned source identities, bar, executable builds and global dry runs."""
import hashlib
import json
import subprocess
import sys

import inputs
import readback as score


def smoke(plan):
    batches = []
    for i in range(plan["batches"]):
        samples = [dict(round=r, file=f, threads=t, arm=a, position=k, hash=score.DIGEST,
                        cpu=1.4, wall=.26, api_s=.12, read_s=.02, verify_s=.06,
                        rss_kb=900000, termination="success")
                   for r,f,t,a,k in score.measure.expected_cells(
                       plan,score.measure.batch_rounds(plan,i))]
        batches.append(dict(index=i,machine={},samples=samples))
    # Cover a zero contrast, a small win, one slower build, RSS, uncertainty.
    for d,j,rss,expected in (
            (1.,1.,900000,"STOP"), (.996,.999,909000,"KEEP"),
            (.99,1.,900000,"STOP"), (.98,.98,909001,"STOP"),
            (.995,.995,900000,"STOP")):
        for b in batches:
            for s in b["samples"]:
                name = s["arm"].partition("@")[0]
                ratio = {"ordered":d,"ordered32":j}.get(name,1.)
                if (d == j == .995 and name.startswith("ordered")):
                    ratio *= (1.06 if s["round"]//8 % 2 else 1/1.06)
                s["api_s"] = .12 * ratio
                s["rss_kb"] = rss if name.startswith("ordered") else 900000
        result = score.compare(plan,batches)
        if result["verdict"] != expected:
            raise ValueError((d,j,rss,result))
    damaged = batches[0]["samples"][1]
    for key,bad in (("hash","bad"),("api_s",float("nan")),("position",100),("rss_kb",0),
                    ("termination","abnormal")):
        original = damaged[key]
        damaged[key] = bad
        try:
            score.compare(plan,batches)
        except (score.measure.MeasureError, ValueError):
            pass
        else:
            raise ValueError(f"accepted corrupt {key}")
        damaged[key] = original


def validate(dry):
    plan = json.loads(score.PLAN.read_bytes())
    score.coop.validate(plan)
    errors = score.measure.validate_measure(plan)
    if errors:
        raise ValueError(errors)
    m = plan["measure"]
    for path,digest in {**plan["sources"], **m["builds"]}.items():
        if hashlib.sha256((score.ROOT/path).read_bytes()).hexdigest() != digest:
            raise ValueError(f"registration differs from {path}")
    if (plan["roles"] != dict(baseline=inputs.BASE,candidate=inputs.CANDIDATE)
            or plan["compiler"] != inputs.COMPILER or plan["jcc32"] != inputs.JCC
            or plan["inputs_sha256"] != [inputs.STOCK, inputs.ORDERED]
            or m["threads"] != [10]
            or tuple(a.partition("@")[0] for a in m["arms"]) != inputs.ARMS):
        raise ValueError("wrong roles, compiler, sources or grid")
    smoke(plan)
    if dry:
        score.measure.prepare_batch(plan)
        for i in range(plan["batches"]):
            rounds = score.measure.batch_rounds(plan,i)
            subprocess.run([m["ab"], "validate", "run", "target/ordered-rank-dry.jsonl",
                            "--arms", ",".join(m["arms"]), "--threads", "10",
                            "--round-start", str(rounds.start), "--rounds", str(len(rounds)),
                            *m["args"], *m["files"]], check=True, cwd=score.ROOT)
    print("verified registration",score.coop.registration_digest(plan),
          "including all dry commands" if dry else "and synthetic scorer checks")


if __name__ == "__main__":
    if sys.argv[1:] not in ([],["--smoke"]):
        raise ValueError("expected no argument or --smoke")
    validate(not sys.argv[1:])
