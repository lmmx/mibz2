# Upper bound on the delimiter constructor's instructions

Follow-up to [ends-price](../ends-price/README.md) ([journal entry](../../../../docs/journal/2026-12-08-exchange/2026-12-10-2130-seat-a-constructor-ir.md)). [build.py](build.py) compiles two transient copies of the unchanged leap/forest prototype: `full` (original records) and `compact` (horizon's `units.inc`, substituted as `lanes.py` does, without the two-ended sink). It requires each copy's CSV to match the prototype's (the third copy, `compact-giveaway`, removes the terminal compiler call, the comparison-only raw spellings and the zeroed byte stack, and returns after routing, so it is checked only to run), then runs both under Callgrind with instrumentation only inside the colon constructor, dumping at three boundaries. [sum.py](sum.py) sums the 233 dumps per boundary into [results.csv](results.csv).

The prototype keeps its assertions (it refuses `NDEBUG`), plus `.at()`, a `std::string` word stack, a libgcc popcount call (no `-mpopcnt`), and the comparison-only raw spellings. So these are **upper bounds** for an engineered constructor of the same design, not its price. g++ 13.3 `-O3 -g`, valgrind 3.22.

Reproduce: `python3 -B build.py WINDOWS OUT && python3 sum.py OUT` (about 2.5 min). The full and compact rows are deterministic: two separate runs gave identical totals.
