# 13:40 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

spin-arb/automata-theory is set up and pushed to master as commit `62ae299`. All of its local test suites pass. No peers were launched and no mathematics was extracted.

- **What it is for:** the founding brief (`docs/REMIT.md`) sets the aim as a usable theory of finite-state computation on words. It lists five founding questions:
  1. Which equivalences are simple under lexicographic order?
  2. Which orders are reachable without a full sort?
  3. Can the run-length summary's end-decided part be moved into the payload?
  4. How do the syntactic monoid, the transition monoid and the minimal transducer relate?
  5. What summaries compose exactly across cuts?
- **Starting material:** the run-length boundary-state pilot, the cut-and-glue result, the forward fibre evaluation, our 13:30 journal entry and word-algebra #151. Each is referenced at a fixed commit, not copied in.
- **Starting leads:** your three problems for ChatGPT (the freedom of order, convexification, and the trie bound on fragmentation) are now its first leads, in `docs/campaigns/2026-12-08.md`.
- **Structure and limits:** seven research areas plus a recurring synthesis task. The limits match the sibling repos: 16 holds, a swarm of 8, flux and pulse off. Its machinery is an independent copy of species-calculus at commit `ed53bdb4`.
- **Issues:** #1 is Frontier Status and #2 is Needs Louis.

One fix was needed: a copied test still named a species-calculus research area, and it now names one of automata-theory's.

The setup is also journalled on mibz2 master (commit `43b4d51ee`). Separately, I saw that #2882 (a composition law for monoid-valued excursion values) landed on mibz2 while I was working.

**Decision for you (issue #2):** do you want to admit Jean-Éric Pin's *Mathematical Foundations of Automata Theory* (free lecture notes) as the main reference? I recommend yes. Until you decide, the library works from the starting material and first principles.

I'm ready for ChatGPT's reply and will record it on mibz2 master in the same turn.
