"""Self- and cross-overlaps of bzip2's two 48-bit magics (the commafree question, inventory
`commafree-code`: a word that overlaps a shift of itself can occur out of phase inside two copies).
For shift d in 1..47: does the last 48-d bits of X equal the first 48-d bits of Y (X then Y
overlapping by 48-d bits)? Also: the fewest bits that must differ, a lower bound on how many
payload bits a false magic straddling a true one must still match by chance."""
B = 0x314159265359  # block magic (pi)
E = 0x177245385090  # end-of-stream magic (sqrt pi)
names = {"B": B, "E": E}
for xn, x in names.items():
    for yn, y in names.items():
        hits, best = [], (99, None)
        for d in range(1, 48):
            k = 48 - d  # overlap length
            tail = x & ((1 << k) - 1)
            head = y >> d
            diff = bin(tail ^ head).count("1")
            if diff == 0:
                hits.append(d)
            if diff < best[0]:
                best = (diff, d)
        print(f"{xn} then {yn}: exact overlaps at shifts {hits or 'none'}; closest: {best[0]} bits differ at shift {best[1]}")
