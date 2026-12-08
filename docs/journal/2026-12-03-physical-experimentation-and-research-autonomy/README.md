# Physical experimentation and research autonomy

3 December 2026

A developing narrative about why the ability to test algorithms on the physical workstation is foundational to the research programme, and why the cooperative experimental lifecycle matters. This directory will preserve successive discussions and elaborations, separately from the technical migration audit in [Cooperative queue and the research frontier](../2026-12-03-cooperative-queue-frontier-integration.md).

## Opening reflection: the workstation as an experimental instrument

The owner observed that today had been something of a wasted opportunity to run experiments on the workstation, but that continuing to run them before rewriting the way the work is done was uncomfortable. The hope is to move on from process work to actual algorithmic experimentation; getting the experimental capability working was nonetheless somewhat existential to the project. We need the ability to test things.

The following response begins the narrative.

---

I think today has exposed a fundamental constraint on the research programme.

We had reached a point where we could generate promising algorithms and architectural variants considerably faster than we could establish their actual value on the target machine. Increasing swarm activity alone would have exacerbated that imbalance.

The workstation was effectively becoming a downstream acceptance department rather than an experimental instrument.

What we've done today should change that relationship.

**The intended outcome is a shorter scientific feedback loop:**

```text
           Hypothesis
           ↗        ↘
Interpretation      Implementation
           ↖        ↙
        Physical experiment
```

Repeated within an investigation, with independent investigations sharing the workstation cooperatively.

Rather than spending hours developing a sophisticated composition before discovering that its physical behaviour is disappointing, researchers should be able to interrogate the machine throughout development.

There is still an enormous amount of interesting algorithmic material in the frontier. The mathematical discoveries, permutation representations, partial construction techniques and decoder compositions haven't gone anywhere.

I would now be quite strict about ending this infrastructure phase:

- Complete the migration.
- Resolve substantive independent review findings.
- Demonstrate the functioning physical research loop.
- Return to autonomous preference swarms.

No further speculative process improvements unless actual research encounters a material obstruction.

The opportunity cost of today is real, but reliable experimental capability is foundational to the 10 GB/s ambition. **The infrastructure should now recede into the background and let the algorithmic research become the principal activity again.**
