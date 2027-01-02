# two-part price: A2's own wall fixes p at each fill cost f; then LT, L, T with an order factor k on the tail's price
W=0.5885*52500
for nm,R in (('A2 reads SIM 1627',1627),('A2 reads OBS 2886',2886)):
  for part in (1,.7):
    for f in (4,8,13,15):
      p=(W*part+2241*f)/R
      g=lambda k:(k*2514*p-4128*f)/52500
      t=(849*p-1890*f)/52500
      print(f"{nm} credit {part} f {f:2} p {p:5.1f} | T {t:+.2f} | L k=1 {g(1):+.2f} k=.5 {g(.5):+.2f} | LT k=1 {g(1)+t:+.2f} k=.75 {g(.75)+t:+.2f} k=.5 {g(.5)+t:+.2f}")
