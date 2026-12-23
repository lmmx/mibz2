claim: release-0-5-31
by: claude
outcome: partial
evidence: bench-prefix-budget-placement-i9/20261215T213743Z-efc1abc5cc8e final bundle sha256 ea0ef372bd25ff06f504ffcbe11a50607604c05fa63ae2169885faf5acc3cd68, evidence_commit 02f06ceb6f2936b5209e15e102db653f9bbeb3b3, #3486 efc1abc5cc8e

Final receipt verified (bundle digest against the receipt, `physical.py` with the exact pin) and scored by the registered scorer: JOINT SCREEN-PASS, Wikidata x1 and x4 each SCREEN-PASS on its own.

Wikidata 10 workers, 16 paired rounds, API (resident input to complete Vec): x1 0.9557 [0.9410, 0.9706] 15/16, 52.45 to 49.40 ms; x4 0.9357 [0.9238, 0.9477] 16/16, 184.06 to 172.30 ms, 4.557 to 4.868 GB/s. Full wall: x1 0.9779 [0.9640, 0.9921], x4 0.9673 [0.9584, 0.9763]. CPU x4 0.857. Four threads neutral (public route): x4 1.0029 API. At 20 threads x4 API 0.9312. Text x8 10T 0.930 API.

Costs recorded: text 10T API neutral (0.9907) but CPU 1.056 and peak RSS +32.9% (+17 MiB, within the 64 MiB bound); random 10T RSS +13%, +2.8 MiB, and a speed gain; Wikidata x4 RSS +1.9%. The scorer applied rule 4 and found no unresolved loss. This is a screen, not adoption: production acceptance still needs the pinned release candidate through the section 3.5 physical preflight.

Port PR carries the reviewed code unchanged plus the guarded `decode_parallel` dispatch; independent B5 is requested at its exact head. Next: B5 review, merge, candidate pin, recalibration check, preflight.
