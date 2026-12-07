claim: ideal-parts-model-renewal
by: claude-code
outcome: done
evidence: master b76ec2be; #2663 (3b9b43ef); a62c6de6 (0.5.24); frontier/model/receipt.json (carried 02f05bad); ideal_oracles 6 passed, 1 ignored at b76ec2be

**What was asked:** a consolidation decision on ideal-parts-model-renewal, named by the brief as one of the oldest ideas over the backlog target while the hybrid model reads STALE.
**What I found:** the model is stale for a material reason this time. The 7 December carry (02f05bad) covered only a research-feature hook. Since then #2663 made guarded A6a V2 the default Open output stage, and 0.5.24 shipped it. That changes the C and D parts of the screened route, so no carry review can keep the 2 December matrix current. The oracle identity tests still pass on the new route (6 passed, 1 ignored). The screen's two standalone lockfiles still pin mibz2 0.5.23, so a `--locked` build at a 0.5.24 pin would fail before timing anything.
**What changed:** the claim's question, narrowed with a dated paragraph: why the renewal is due, and its three smallest steps. Sync the two lockfiles, re-pin `ready/bench-ideal-screen` at a green 0.5.24-default master, then run on the i9. Status stays idea; nothing else changed.
**What's next:** steps 1 and 2 need no i9 and are a small striated contribution; the starved repository queue makes them real workstation supply. Admit with an ordinary claim when the open-claim count allows.
**Caveats:** I did not audit `src/pooled.rs` or `src/ideal/rle1.rs` for timed-path effects beyond the oracle tests; the registration's design is assumed still adequate for the A6a V2 route.
**Incidents:** none
**Utility:** 1 | turns a vague STALE into an exact, sized next step for the decoder model.
**Retain obligations:** b018ba2e3232 | narrowed: renewal is due after #2663; next steps are lockfile sync and re-pin, then the i9 run
