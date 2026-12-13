claim: decoder-composition--line-rendezvous-charged
by: claude-code
outcome: done
evidence: [probe](../../research/composition-probes/line-rendezvous-charged/README.md), [plan frozen at 5caa0c65d3](../../research/composition-probes/line-rendezvous-charged/PLAN.md), d5234fd9f044f532ac46c6a9de5d716f69a80e59, 97e537db228dbafdcd10e7d9c0d8f90bfc418cb2

Line-rendezvous's F/Q (0.860) charged for building the O program from symbol tapes on the same four CPUs. Charged F/Q 1.00805, 5/12: not material. The copy phase alone still gives 0.917, 10/12, −2.3 ms, but construction is about 95% of every arm's wall. Construction alone takes 2.6 times the stock decoder's whole four-thread decode (176 ms, parse included). All 39 samples byte-exact; withholding the copies leaves 246/246 copy-needing blocks wrong. Local VM only. No i9 or adoption.

Utility: 1 | A schedule's saving is worth pricing only once the program it schedules is cheap. This one costs 17–19 times its copies.
