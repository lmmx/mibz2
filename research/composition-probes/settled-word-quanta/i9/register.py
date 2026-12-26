"""Print the plan from the reviewed paths, before creating the registration commit."""

import argparse
import json

from assemble import BASE, HERE, REPO, digest
from roles import ARMS, CONTROLLER, FILES, WRAPPER
from score import INVESTIGATION, registration

EQUAL = [
    "env.sq_builds",
    "env.cpus_allowed",
    "env.cores",
    "env.core_cpus",
    "env.cpu_quota.state",
    "env.cpu_quota.cpus",
    "env.machine.cpufreq_driver",
    "env.machine.governor",
    "env.machine.epp",
    "env.machine.turbo",
    "affinity",
]


def plan(candidate, design):
    note = (
        f"One i9 transfer screen for {design} over {BASE}. "
        "10 workers, unpinned, fresh decode_parallel output. Primary paired api_s on "
        "wikidata-x4 in D and J, trial over matched. Same static AVX2 and PCLMULQDQ. "
        "Plain builds contextual only. The pinned ab controller builds and audits all "
        "six binaries, archives the machine paths in env.sq_builds and verifies "
        "the x4 output SHA and requests an instruction count per arm before each "
        "settle. Check times are discarded. No other timing or new flags. "
        f"See {HERE.relative_to(REPO)}/README.md for the forecast, protocol and decision. "
        "No adoption authority."
    )
    body = dict(
        schema=2,
        purpose="transfer-confirmation",
        investigation=INVESTIGATION,
        investigation_budget_seconds=3600,
        roles=dict(candidate=candidate, baseline=BASE),
        note=note,
        batches=2,
        rounds_per_batch=24,
        warmups=1,
        batch_seconds=1800,
        budget_seconds=3600,
        measure=dict(
            ab=CONTROLLER,
            arms=ARMS,
            threads=[10],
            files=FILES,
            args=["--settle", "0", "--unpinned", "--prespin-ms", "100", "--sysfs-state"],
            settle=dict(seconds=30, interval=1),
            telemetry=False,
            regime=dict(equal=EQUAL),
            builds={k: digest(REPO / k) for k in (WRAPPER, CONTROLLER)},
        ),
    )
    registration(body)
    return body


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("candidate")
    args = p.parse_args()
    trial = json.loads((HERE / "frozen.json").read_bytes())["design"]
    print(json.dumps(plan(args.candidate, trial), indent=2))
