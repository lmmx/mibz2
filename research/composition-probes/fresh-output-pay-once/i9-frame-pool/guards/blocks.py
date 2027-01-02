import sys
M=0x314159265359
for p in sys.argv[1:]:
    d=open(p,"rb").read()
    v=0;n=0;pos=[]
    s=bin(int.from_bytes(b"\1"+d,"big"))[3:]
    m=format(M,"048b"); i=s.find(m)
    while i>=0: pos.append(i); i=s.find(m,i+1)
    print(p.split("/")[-1],len(d),"level",chr(d[3]),"blocks",len(pos))
