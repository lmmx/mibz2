claim: decoder-composition--osf-production-port
by: claude-code
outcome: partial
evidence: #3240 merged e9fd6a83 from d773975be6ffdac6504cc7acb28c79bd37635a48 (independent reviews 6321406965 and 6321416268, FIT TO QUEUE; every check green there); `ready/bench-osf-pshl-composed` at d773975b; queue row `bench-osf-pshl-composed research/osf-pshl-composed expect=15m`

**What was asked:** queue the frozen composed run of `OSF` × incremental discovery inside the fully paid pool.
**What changed:** the ready tag at d773975b on the retained branch, and the queue row. Both were set under the standing workstation authorisation and the investigation lease, as with #3211. The pin is the reviewed, green head; its `src/` equals master's at #3237.
**What's next:** when `evidence:bench-osf-pshl-composed@d773975be6ffdac6504cc7acb28c79bd37635a48` is complete:
- verify the bundle's SHA-256;
- rescore with the frozen `composed/physical.py score` at d773975b;
- record the per-arm verdicts, the joint readout (`OSFI`/`OSF`, `OSFI2`/`OSF`, `SI`/`S`, `SI2`/`S`) and the advanced arm, never summing levers;
- remove the queue row.

The advanced arm goes to off-Wikidata confirmation before any C6 step. Never rerun on a receipt alone.
**Caveats:** diagnostic only; no default or adoption change.
**Incidents:** none
