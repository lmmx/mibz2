claim: decoder-composition--hex-histogram-hint-census
by: claude-code
outcome: done
evidence: research/composition-probes/hex-histogram-hint-census/ (protocol b10d802c frozen before data; rule frozen at 40351046 before held-out read); corpora/wikidata.bz2 SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915; parity against research/synthesis/open-residual-run-floor/data/per_block_run_floor.tsv (233/233 blocks, held-out ΣV 13,525,480)

**What was asked:** the workload-specialisation lead's hex-aware census, frozen on training blocks, scoped by the 22:59 correction to the histogram's "whether to try a path" role.
**What I did:** counted, on all 233 Open-admitted Wikidata blocks, the shipped kept-set visits on GUID positions and four pre-walk histogram features; froze a threshold rule on the 117 training blocks, committed it, then judged it once on the 116 held-out blocks.
**What it means:** WORKLOAD_UNIFORM. Every Open block is hex-heavy (GUID share of visits ≥ 20.8%; held-out aggregate 31.0%), so a per-block hex gate buys nothing on the target workload: "Open-admitted" already reaches 100% of GUID visits with no misfire. Whether a hex path is worth anything rests on the GUID-ceiling oracle alone. The histogram estimates the GUID visit count well (`39.54·c['$']`, median error 2.3%) but, as corrected, never placement. Quote-delimited 40-hex reference hashes add 18.6% of held-out Open visits; they repeat (20 November journal), so they belong under the reuse question, not the GUID ceiling.
**Next:** the GUID-ceiling oracle arm (decoder-composition lead) needs no detector on this workload; price the hash40 class separately under the dictionary-keyed reuse lead.
**Incidents:** none
**Utility:** 2 | closes the detection half of the hex lead with a frozen held-out verdict and sizes the ceiling's applicable share.
