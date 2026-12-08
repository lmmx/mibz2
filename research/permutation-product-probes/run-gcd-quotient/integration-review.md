# Independent integration review

Reviewed source head `3c025dc0e48be8eca2645a4795c94cc374c7c29f` on 2 December 2026.
The frozen registration, reference, verifier, product proof and preserved
`checks.json` were read together. All three SHA-256 artifact pins in the raw
checks match their files. No scientific run or timing measurement was repeated.

The stable LF equation is valid for arbitrary columns: within each q-sized
constant group, exclusive rank is q times the reduced rank plus the residue.
Histogram starts also scale by q, so the inverse FL preserves the same residue.
This justifies all original-coordinate queries and the q-copy cycle statement.
The verifier's stable sorting constructs FL independently of the reference's
counting sort, and checks the inverse, labels, cycle multiplicities and output.

The maximality argument is correctly restricted to aligned, uniform,
label-preserving groups. It makes no claim about arbitrary conjugacies. The
consumer advances before emission and repeats/truncates to n bytes, so it does
not assume an arbitrary column's marked cycle divides n. Constructor validation
rejects bools as integers and checks overflow before reduced row allocation;
the input run tuple itself costs O(r), already charged in the product receipt.

No correctness objection or production change is identified. Existing walkers
already repeat short cycles; the receipt correctly declines a q-fold walk gain.
Any future adapter still owes actual run-divisor prevalence and paid extraction,
construction, mapping and output costs.

Integration remains gated by exact-head CI and the ordinary pre/post merge
checks. At the reviewed source head, GitHub returned no check runs and no commit
statuses (aggregate pending); absence is not a passing result. The continuation
and PR body carry the current final pin and next action.
