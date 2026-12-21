"""Reproduce the cooperative registration for this fixed source pin."""
import json
from pathlib import Path

import build

CANDIDATE = "bfec3a06e3ba0d441a2131bbf91120a4531afb79"
TREE = "82ebc3deb2f2b312931123e46dae55826d0d45ec"


def registration():
    screen = build.screen
    old = json.loads(screen.V5.read_text())["measure"]
    sources = [
        build.V5, screen.V5, build.HERE.parent.parent / "factorial-stack-composition/asm_check.py",
        *(build.HERE.parent / p for p in ("codegen.py", "screen.py", "RULE.md")),
        *(build.HERE / p for p in ("build.py", "score.py", "validate.py", "register.py")),
        *(build.ROOT / p for p in ("Cargo.lock", "Cargo.toml", "rust-toolchain.toml", "src/open.rs",
                                   "src/open/dispatch.rs", "src/pooled/par_fused.rs", "examples/ab.rs",
                                   "bench/coop_measure.py"))
    ]
    return dict(
        schema=2, purpose="comparative-development",
        investigation="decoder-composition--post-mtf-dispatch",
        investigation_budget_seconds=7200,
        roles=dict(candidate=CANDIDATE, baseline=screen.PIN),
        source_tree=TREE, compiler=build.TOOLCHAIN,
        question="Can a paid routing decision after MTF/RLE2 on the recycled worker retain "
                 "the matched RBS stack's Wikidata advantage and resolve non-Open guards "
                 "with the AVX2 scanner fixed in all arms?",
        decision_rule="Apply RULE.md and i9/score.py to the complete i9 10T grid. In both "
                      "layouts require upper 95% Wikidata route/base <1, all guard point "
                      "ratios <=1.015 vs both controls and peak RSS <=1.10x base. Either "
                      "Wikidata route/star <=0.990 with upper <1 in both, or <=1.010 with "
                      "upper <=1.015 in both and runs/pattern <1 with upper <=1.015 vs both "
                      "controls in both. Exact digests, no fallback, checked code generation.",
        note="Original v5 clock and workload. Wikidata x4 and five breadth files. The ab.py "
             "adapter delegates to stock locked ab via prepare_batch and includes verified "
             "binary digests and machine-code checks in machine.env.post_mtf_build. "
             "Opt-in comparative development only, no adoption or release decision.",
        sources={str(path.relative_to(build.ROOT)): screen.sha(path) for path in sources},
        batches=4, rounds_per_batch=36, warmups=1, batch_seconds=1200, budget_seconds=1800,
        prepare_ab=old["prepare"],
        measure=dict(
            ab=build.DRIVER, arms=[a + "@" + build.CHILD for a in build.ARMS], threads=[10],
            files=old["files"], args=old["args"], settle=old["settle"], telemetry=False,
            regime=dict(equal=[*old["regime"]["equal"], "env.post_mtf_build"]),
            builds={p: screen.sha(Path(p)) for p in (build.DRIVER, build.CHILD)}))


if __name__ == "__main__":
    print(json.dumps(registration(), indent=2))
