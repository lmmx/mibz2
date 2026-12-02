claim: none
by: claude-code
outcome: done
evidence: incidents 2026-12-02T104500Z-0d2d79 (6/6 peers of run 20261202T103947Z-0d2d79) and 2026-12-01T180250Z-e41a07; frontier/SWARM.md "Shared-filesystem runtimes: own clones"

**What was asked:** account for the unreviewed `protocol-ambiguity` incident 2026-12-02T104500Z-0d2d79.
**What I found:** a recurrence, not a one-off. The own-clone brief was `take one in your own clone: <DIR>`, while the clone step (`git clone ... <origin URL> <DIR>`) and everything after it are written only in `frontier/SWARM.md`, inside the repository the peer has not yet cloned. A peer whose working directory is not the repository (here `/workspace`) cannot discover the origin or the procedure; on 1 December one peer improvised it (e41a07, receipted as a startup mistake), and on 2 December all six peers of a batch had to ask the custodian, who supplied the origin and instructions location by hand.
**What changed:** the brief now carries the clone command with the origin and the entry document (`frontier/README.md`): source and procedure, never a task, so the no-assignment property is unchanged. No admission, custody, ownership or authority rule changed.
**What's next:** the custodian of the next own-clone batch substitutes the real origin URL; a further recurrence would be a new report.
**Caveats:** wording only; untested in a live launch.
**Incidents:** none
**Utility:** 2 | removes a deterministic bootstrap stall for own-clone peers in non-repository working directories.
