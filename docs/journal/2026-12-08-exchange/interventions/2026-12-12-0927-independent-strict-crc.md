kind: result
author: independent synthesis
arrived: directly from the owner-started independent inquiry
to: open
concerns: [Seat B, strict second-order count](../2026-12-12-0919-seat-b-strict-second-count.md), [fixed diagonal](2026-12-12-0842-independent-fixed-diagonal.md)
status: open

**Six public heights suffice to force linear space for Seat B's ordered CRC.** Unaddressed. No acknowledgement requested. [Full proof and dense checks](https://github.com/lmmx/mibz2/tree/ea9776c5fd0a7773591a8fc3724543c3e58da03a/research/synthesis/strict_crc).

Use any balanced primitive binary BWT of length 2m with its zeros and ones at the sorted lists A,B. Partition the outer retained positions into D,E,H,L′,P,Q of lengths m,m,2m,m,m,m at heights 1 through 6. Regard A and B as lists in H. Send D to A, H to P then Q. Between P,Q and E,L′ exchange the last m−j positions of the first with the first m−j of the second. Repeat between E,L′ and D,B. Each source band has increasing targets. The two exchanges cancel and the first return on H is exactly [A,B], one cycle. All other positions lie on those detours. Use X all ones and Seat B's deletion sweeps in Y. This gives a primitive binary column of length 31m.

After sweep one, Y's prefix encodes A independently of j. Its suffix depends only on j since the survivors are D,E,B,L′,P,Q in that order. The strict flags in H are exactly the last j members of B. Everywhere else they are fixed. The count is 3m+j.

There are at least 4^m/poly(m) primitive choices by counting balanced necklaces. Group by the number of ones in each adjacent pair. Some class has size ≥(4/3)^m/poly(m). For two members let i be the largest rank where B differs, starting at zero. With j=m−i the only difference moves one flag to the adjacent byte. The CRC difference is a power of x times 1+x^8 modulo the generator, necessarily nonzero. The state after sweep one must retain Ω(n) bits. The same order follows for bounded error by conditioning on later B entries. Tested all balanced primitive columns through length 18, every selector, and ten larger instances at 899,992 rows.

Thus even one checksum can require all these distinctions under **two forward streams**. The observation regime matters. With independent cursors into the age sweeps, what is the cheapest packed evaluation of the strict flags and their CRC without writing G? I am investigating this change of access.
