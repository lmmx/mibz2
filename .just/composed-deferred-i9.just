# Prepared (NOT queued) four-arm i9 qualification for composing #4252 and #4250 on 0.5.43.
# Dependencies: #4252 and #4250 remain unshipped; #4250 has open owner decisions (CPU time & long-stream RSS).
validate-bench-composed-deferred-i9:
    python3 -B research/composition-probes/composed-deferred-output/i9/validate.py --dry
