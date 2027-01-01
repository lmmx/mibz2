# B, level-weighted ownership and delivery reserve

A failed. See vm/paired.txt and vm/hwm.txt. At 4T both x1 layouts lost,
text lost on wall and last byte, and long periodic time trended up.
Retire review-copy.json permanently. No physical attempt. The 4T arm
still allowed every worker on the full-size periodic files. Two owners
beat four on the diagnostic for large short-span jobs, while smaller
tables benefited from four.

Keep A's four-span evidence requirement. Budget 18 BZh level units
(about two full scratch sets from the sweep), clamped to two through
four owners, with two more positions for delivery. For the wide path
reserve the caller for delivery once even one full-size output (~0.86
MiB) has accumulated behind a busy head. A allowed six MiB of backlog
before declining a steal. Avoid getting trapped in a long decode when
the next burst of data is almost ready. Keep stealing on short groups
within their tighter window. Risk of idling a core under skew.

Relative to the same stock pin and gates in FORECAST.md, expect i9 10T
x1 and x4 0.85–0.93 each, text wall and last byte 0.85–1.00, short periodic
0.95–1.12, long periodic 0.88–1.02 with CPU 0.55–0.90 and RSS below stock.
Other ranges unchanged. VM 4T expectation x1 0.90–0.99, x4 0.85–0.95,
text 0.90–1.00, periodic 0.85–1.00, with lower peak memory on long periodic.
The six-block tail is a real risk. No gate changes. Use twelve balanced
rounds with one prior x1 warmup per binary given wide A intervals, streaming
input verification to avoid inflating the inherited RSS floor. Keep the
same four physical core override and both native and oversubscription checks.
