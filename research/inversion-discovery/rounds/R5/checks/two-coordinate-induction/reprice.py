"""Re-solve the inventor's LPs (imported read-only) at a links-hop realisation of a tile:
a D->D links hop (chase 1.433, s3) + per-hop wire 0.338 + band-word append (spell 1.729 or word_copy_le16 0.52),
split over the 2 tiles of the hop. Writes nothing in the inventor's tree."""
import sys
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import lpbound2 as L2, lpbound3 as L3
cases = [("links hop + full spell /2", (1.433 + 0.338 + 1.729) / 2),
         ("links hop + word_copy_le16 /2", (1.433 + 0.338 + 0.52) / 2),
         ("chase only /2 (lower)", 1.433 / 2)]
for tag, T in cases:
    for PIECE in (15.0, 5.92):
        h = L3.solve(T, PIECE, 3.162)
        p = L2.solve(T, PIECE, 2.451)
        print(f"TILE {T:.3f} ({tag}), PIECE {PIECE}: hybrid body {h['body']} (saving {107.65-h['body']:.2f}, open share {h['open_share']}, |S| {h['S']}, P {h['P']}); pure body {p['body']}", flush=True)
