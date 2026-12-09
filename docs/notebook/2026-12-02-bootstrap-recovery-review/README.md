# Bootstrap recovery admission: independent review

Reviewed PR #2291 at `61920d921b24f6f75edcd9bdc7334454fe8528a4` against
the current owner-authorised exception in `frontier/SWARM.md`. This is a review
of admission, bounded expenditure and custody enforcement, not runtime
qualification. No live bootstrap charge or paid launch was attempted.

Run `python3 docs/notebook/2026-12-02-bootstrap-recovery-review/reproduce.py`.
It uses the proposal's own frozen motivating fixture and prints five reproduced
observations. Its assertions preserve the observed defects; they are not future
acceptance tests. Convert them to refusal regressions when repairing the proposal.

1. **Retirement is asserted, not verified.** `bootstrap_settle_ledger` accepts
   forty zeroes as retirement evidence. It never reads the referenced object or
   verifies its relationship to the charged peer, native completion, preservation,
   released ownership or original operation. Once marked retired, a second charge
   becomes possible. Reuse the existing finite-run custody verification and bind
   its exact verified receipt to the attempt; a valid-looking hash is insufficient.
2. **Existing unresolved custody is ignored.** `_bootstrap_inputs` reads the
   registry but never invokes the existing independent custody checks over run
   history. `bootstrap_verdict` ignores even the supplied original record's
   custodian and terminal peers. The same custodian with an unresolved/unknown
   terminal peer is admitted. Check exact current run revisions and native
   independence, including stopped historical exceptions no longer in the registry;
   unknown or same custody must refuse. Preserve the ordinary finite-run boundary.
3. **An unrelieved episode can restart.** Deadline closure records no relief
   evidence. Once closed, another operation tag with the identical unresolved root
   obtains attempt one. The specification forbids cloned episodes and requires
   actual verified prior relief before a later distinct episode. Preserve the
   obstruction/operation lineage and relief fact across closure; a new tag and a
   new two-charge budget must not erase an unresolved obstruction's spent budget.
4. **The clock begins too late.** `bootstrap_apply` starts two hours at first
   charge. Read-only diagnosis records no first qualifying obstruction checkpoint.
   A first charge is also accepted one second before the original custody deadline,
   creating a new two-hour window. Freeze the first qualifying checkpoint and
   original operation bounds durably; enforce the 30-minute reserve against the
   applicable fixed deadline. Do not infer a fresh allowance merely from a late
   charge. The current pure tests instead assert a fresh 120-minute clock.
5. **The workflow skips the new tests.** `.github/workflows/frontier.yml` runs
   `python3 tests/test_swarm.py`; `unittest.main()` occurs before
   `BootstrapRecoveryTests`. Direct execution exits before defining all twenty
   new tests. Move the entry point below all classes and verify direct-script
   collection as well as discovery.

There is also no scoped worker-selection handoff: the successful charge text says
only `take one`. The recovery worker must receive the evidenced recovery root and
necessary-dependency scope required by the runbook, while independently choosing
its claim. An ordinary unconstrained swarm brief does not establish that scope.

The shared pure projection and CAS charge are useful foundations, but passing
their current cases does not establish these missing authority boundaries.
Keep activation inactive pending one focused repair and independent review of its
exact head. The original frozen stop test and historical pulse closure remain
unchanged. No new claim, scheduler, or native lifecycle capability is proposed.

Validation: `python3 -m unittest discover -s tests -p test_swarm.py` passed all
145 imported cases in 223.409 seconds, including the twenty bootstrap cases that
direct execution skips. The five-observation reproducer passed. `frontier.py
check` reported zero errors and the expected protected-path review warning;
`git diff --check` passed. Passing existing tests does not resolve the reproduced
authority gaps.
