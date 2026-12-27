"""Writes `plan.json`, the proposed registration, from what lies here: `freeze.py`. A registration is these bytes copied to
bench/cooperative/bench-joined-front-i9.json; nothing here registers, queues or runs anything."""
import hashlib
import json

import arms
import score

HERE, ROOT = arms.HERE, arms.ROOT
MINE = HERE.relative_to(ROOT).as_posix()
THEIRS = {  # the same files and digests as bench-strip-constructor-lb64-i9
    f"{MINE}/wikidata-x4.made": None,
    "corpora/wikidata.bz2": arms.WIKIDATA,
    f"{MINE}/wikidata-h06.made": None,
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2": "ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed",
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2": "24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec",
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2": "bc2b45e48ffe998c4bd21a1a1aa653e27a96f7db55fafe26a8296d14da4acfd3",
    "research/pooled-division/corpora/records.bz2": "616e54bd727b056d7ff6fedb2a13c9eb411f2c512cca52ac4a419c131b135c2b",
    "research/pooled-division/corpora/random.bz2": "69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198",
    "research/composition-probes/middle-workers-open/onebyte.bz2": "fe83f12dd7b68f263d44f27080c7c21168eaca3ef9c5f54a73a061b262068bb8",
}


def digest(path):
    return hashlib.sha256((ROOT / path).read_bytes()).hexdigest()


def main():
    forecast = json.loads((HERE / "forecast.json").read_text())
    patches = HERE.parent.relative_to(ROOT).as_posix() + "/patches"
    plan = {
        "schema": 2,
        "purpose": "comparative-development",
        "investigation": "decoder-composition--joined-front-i9",
        "investigation_budget_seconds": 2700,
        "roles": {"baseline": arms.BASE, "candidate": arms.BASE},
        "question": "On the i9-10900K, does the joined front end (lean Huffman lanes, a fast table builder and a dense literal front) shorten one fresh public "
                    "decode_parallel of Wikidata x4 at ten unrestricted workers, and does reading two blocks at once (j) shorten it further than one (j1)?",
        "decision_rule": "One attempt, no repeats. Scored by i9/score.py on api_s: per round log(new/old), geometric mean, 95% t interval over the twelve "
                         "six-round cycles, in each code layout and pooled. An arm is faster if its x4 mean is below 1 in both layouts and the pooled interval "
                         "lies below 1. A faster arm PASSES if no guard loses: Wikidata x1 or h06 loses if the pooled interval lies above 1, any other input if "
                         "it does and the mean is above 1.015, and memory if peak RSS is above 1.05. A faster arm with a loss is LOSS, for Louis to decide; "
                         "every other arm is STOP. If both pass, j is taken only if it is faster than j1 by the same test, else j1. If j's pooled mean against "
                         f"stock is {score.HALF} or more, less than half of the modelled saving arrived, and the model ranks no further front end until that is explained.",
        "note": "All arms are ordinary default release builds of one commit plus one patch, each in the default layout (D) and with 32-byte branch alignment (J; it "
                "reaches the hand-written loops too, with 4 no-ops in one and 8 in the other). A PASS only opens a production PR with its own unsafe review. "
                "research/explorations/compressed-front-end/join/i9/README.md.",
        "compiler": arms.COMPILER,
        "jcc32": arms.JCC32,
        "prediction": forecast,
        "sources": {p: digest(p) for p in [f"{patches}/j.patch", f"{patches}/j1.patch", f"{patches}/digests.json",
                                           *(f"{MINE}/{f}" for f in ("arms.py", "score.py", "validate.py"))]},
        "batches": 2,
        "rounds_per_batch": 36,
        "warmups": 1,
        "batch_seconds": 1500,
        "budget_seconds": 2700,
        "measure": {
            "ab": "target/release/examples/ab",
            "prepare": ["cargo", "build", "--release", "--example", "ab", "--locked"],
            "arms": [f"{k}-{x}@{MINE}/child.sh" for x in "DJ" for k in score.KINDS],
            "threads": [10],
            "files": {p: d or digest(p) for p, d in THEIRS.items()},
            "args": ["--settle", "0", "--unpinned", "--prespin-ms", "100", "--sysfs-state"],
            "settle": {"seconds": 60, "interval": 1},
            "telemetry": False,
            "regime": {"equal": ["env.cpus_allowed", "env.cores", "env.core_cpus", "env.cpu_quota.state", "env.cpu_quota.cpus", "env.machine.cpufreq_driver",
                                 "env.machine.governor", "env.machine.epp", "env.machine.turbo"]},
            "builds": {f"{MINE}/child.sh": digest(f"{MINE}/child.sh")},
        },
    }
    score.PLAN.write_text(json.dumps(plan, indent=2) + "\n")
    print(score.PLAN, score.coop.registration_digest(plan))


if __name__ == "__main__":
    main()
