from gen import *
import sys
# two workers: the padded ones are for the other worker; one list block, buffers of the column's route at levels 7, 8 and 9, then a list block for each
s = int(sys.argv[1]) if len(sys.argv) > 1 else 200_000
A = lst(655_370, 9)
f = [pad(s), col(9), col(8), col(7), A, pad(2*s), lst(699_970, 9), pad(2*s), lst(799_970, 9), pad(2*s), lst(899_970, 9)]
open("files/first.bz2", "wb").write(b"".join(f))
