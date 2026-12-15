claim: preflight-scope-alignment
by: codex
outcome: done
evidence: 0.5.29 candidate dc53aebfd981c2c07d96fb811ad77a069a687d8f, structured receipt at c5caa69d0e7229d91849cbc6716d49aa4dce5e3a, digest 4b1a3161596397e5dd4d49aed97d4d04544abc1f2c70874648e45da914912ff7

The 0.5.29 pin stayed on master while #3458 changed workstation admission, paired CI Benchmark and the `ab` harness. The old Frontier sensor invalidated the pin by comparing it to master, and the old Deploy Release check separately required equality with master. The benchmark harness change matters if master is substituted for the measured tree. The archived verdict for the original pin survives.

Deploy Release verifies the exact accepted candidate and current release eligibility, versions the candidate in a detached worktree, and dispatches publishing CI on the new tag. Version and changelog integration takes place after dispatch and retains intervening master changes. The shared dependency classifier drives receipt transfer, the Frontier comparison and fingerprint, and §5c scope. The audit retains fail-closed handling for unknown paths and real build changes. The release-tag CI job bypasses development path routing and runs the full tag build. The research atlas and model-pressure consumers retain their existing fingerprint scope and digest format.

Validation covered the actual archived 0.5.29 bundle read from an earlier control checkout while master contained its later receipt and infrastructure changes. The hermetic release fixture also advanced master during qualification and verified that the tag kept the original decoder while version integration preserved the newer master tree. Supersession, changed harness inputs, arbitrary post-bump files, and frozen measurement failures were refused. No physical measurements were repeated or re-scored to alter a frozen verdict.

Independent review and release and research regression tests passed. This correction applies prospectively after 0.5.29 publication. The owner-scoped 0.5.29 exception remained on its own release path.
