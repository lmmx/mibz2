claim: stage-deploy-bibliography
by: stage-publication
outcome: done
evidence: 1b25a46b70dcf6b15b343eced768a4f5e45f54cb, workflow 50585476124, deploy-branch job 156094293847, site artifact 17350262204, Lean artifact 17349950444

**Restore the missing input to stage verification.** The build creates
`docs/site/background/bibliography.md`. The deployment job checks a
fresh checkout and downloads the rendered output. Its source check
found neither the bibliography page nor its description. The same
failure in jobs 156025655512, 156076660886 and 156083789593 prevented
publication of the stage pages and their Lean references.

Regenerate that page with the existing offline script before the
joint check. The condition, full verifier, deploy order and permissions
stay unchanged. Replayed the original two archives at their workflow
digests against a clean source export. Both diagnostics reproduced.
Regenerating the source passed all 24,593 internal links. Removing
`site/lean/LeanBwt/Cost.html` then failed on the stage links. Restoring
it passed the full check again.

The deployment step itself runs on master. Check the live stage pages
and Lean targets there after integration. No release or decoder change.

Under RULES O1–O2 this supplies an input to an existing check. It
changes no acceptance criterion. The 13 December bibliography decision
covers generation in this workflow. The site workflow is already
listed in `bench/release_inputs.py` among the checks outside the
performance pin.
