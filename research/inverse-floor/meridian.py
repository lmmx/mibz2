from skips import sums
keys="n m extra bands strict probe direct visits peak pool active alarms count refs spans literal kept ops full lean setup_ns down_ns wire_ns order_ns"
data=sums("meridian","h marks gate",keys)
print("h marks m extra bands strict probe direct visits peak pool active alarms count setup_ms down_ms wire_ms order_ms")
for (h,m,l),d in sorted(data.items()):
    if l==1:
        print(h,m,*(d[k] for k in keys.split()[1:13]),*(round(d[k]/1000000,3) for k in keys.split()[-4:]))
        assert d["m"]==data[h,0,1]["m"]+d["extra"]
        if m: assert (d["alarms"],d["count"])==(12030,12029)
print("h minimum refs spans literal kept ops full lean screen")
for (h,m,l),d in sorted(data.items()):
    if not m: continue
    level="miss"
    if d["ops"]<=9022856 and d["lean"]<=75291579:
        level="lean" if d["full"]>75291579 else "full"
    print(h,l,*(d[k] for k in keys.split()[13:20]),level)
