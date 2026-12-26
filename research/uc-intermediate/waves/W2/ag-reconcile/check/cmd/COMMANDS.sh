#!/bin/sh
# RECONCILE--check: exact sequence (SCR = session scratchpad; captures and checkpoint extractions read-only).
SCR=/tmp/claude-0/s/999598212557/scratchpad; C=/home/user/mibz2/research/uc-intermediate/waves/W2/ag-reconcile/check
LEAN=$SCR/lean/lean-4.37.1-linux/bin/lean
# 1. ledger re-derivation + corrections (reads spi--check E1 line-level JSON; no HELD capture)
python3 -I $C/cmd/ledger_check.py > $C/out/ledger_check.txt
# 2. Lean: copy each checkpoint file from the read-only extraction (hashes = the six refs' blobs), append
#    '#print axioms <theorem>' for the theorems listed in RECONCILE--check s4, compile each copy (exit 0 each)
#    -> out/lean-axioms.txt, out/lean-sha256.txt
# 3. witnesses: checker-generated eBWT columns 901-903 (own generator), reader witnesses 44, 45 (ag-spi-math-basis) and
#    105 (spi-math-basis) copied into a fresh UC_DATA dir; cycle analysis, then W2 fk2 (checked + unchecked) -> ck
python3 -I $C/cmd/witness.py gen $SCR/rcheck/data
python3 -I $C/cmd/witness.py analyze $SCR/rcheck/data/synth 901 902 903 > $C/out/cycles.txt
python3 -I $C/cmd/run_body.py $SCR/rcheck/data $SCR/rcheck/out-own 901 902 903 > $C/out/rerun-own.jsonl
mkdir -p $SCR/rcheck/rdata/synth; for i in 44 45; do cp $SCR/agr-asmb/synthw/synth/b00$i.[LT] $SCR/rcheck/rdata/synth/; done; cp $SCR/agr-smb/synth/synth/b0105.[LT] $SCR/rcheck/rdata/synth/
(head -1 $SCR/agr-asmb/synthw/synth/manifest.tsv; grep -P "^(44|45)\t" $SCR/agr-asmb/synthw/synth/manifest.tsv; grep -P "^105\t" $SCR/agr-smb/synth/synth/manifest.tsv) > $SCR/rcheck/rdata/synth/manifest.tsv
python3 -I $C/cmd/run_body.py $SCR/rcheck/rdata $SCR/rcheck/out-reader 44 45 105 > $C/out/rerun-reader.jsonl
