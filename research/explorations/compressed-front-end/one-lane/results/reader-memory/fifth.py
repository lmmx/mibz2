import sys; sys.path.insert(0, __file__.rsplit("/",1)[0])
from bz import *
from fourth import broken, save
J=lambda n:(f"{0x314159265359:048b}"+"01"*(n*4-24),0)
for n in (14_500,15_000,15_500,16_000):
    save(f"bad-900000+two-junk{n}", stream(9,[broken(900_000)])+stream(9,[J(n),J(n)]))
