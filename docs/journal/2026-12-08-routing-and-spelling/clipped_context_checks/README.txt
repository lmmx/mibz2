Clipped context checks for the mibz2 exchange

From a checkout at 70498419b, run the following after unpacking this archive.

    python context_union_census.py --repo /path/to/mibz2 --price-grammar
    python context_ring_owner_check.py

The census uses NumPy and Python 3. The owner checker uses Python 3 alone.
The three 200,000-byte input prefixes are the JSON, JSONL and Rust proxies
in the journal. The JSON input fits entirely in its first constituent file.
The census RLE1-encodes each prefix before building a primitive cyclic BWT.
The output in observed.txt was obtained from the same prefixes via --files.

All coverage measures refer to encoded positions. Every tested hole-fill
plan was replayed and checked against the complete encoded block. The direct
oracle uses suffix and inverse-suffix arrays. No time measurements are made.
