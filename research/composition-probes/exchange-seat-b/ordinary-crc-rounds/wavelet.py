"""Compute the full checksum on the alternating-permutation family by joint passes."""

from array import array


class Reader:
    def __init__(self,family,open_heads):
        self.f=family
        self.open_heads=open_heads
        self.passes=0

    def scan(self,select):
        """Yield selected contiguous groups; consume each raw bit in forward order."""
        xs,ys=self.open_heads()
        self.passes+=1
        for _ in xs:
            pass
        for who in ('A','B'):
            for h,r,group,_ in self.f.groups:
                width=len(group) if who=='A' else sum(v>1 for _,v in group)
                representative=group[0][0]
                if self.f.owner[h]==who and select(h,r,representative):
                    yield h,representative,(next(ys) for _ in range(width)),width
                else:
                    for _ in range(width):
                        next(ys)
        for _ in ys:
            pass

    def masks(self):
        f=self.f
        layers={0:'v',f.length+1:'u'}
        b=(f.m-1).bit_length()
        answers={}
        def select(h,r,unused):
            return h in layers and r==len(f.prefix[h])+1+2*b+4
        for h,_,stream,width in self.scan(select):
            assert width==3*f.m
            bits=bytearray((f.m+7)//8)
            for i in range(f.m):
                triple=tuple(next(stream) for _ in range(3))
                assert triple in ((1,0,1),(0,1,1) if layers[h]=='v' else (1,1,0))
                if triple!=(1,0,1):
                    bits[i//8] |= 1<<(i%8)
            answers[layers[h]]=int.from_bytes(bits,'little')
        return answers['v'],answers['u']

    def transport(self,requests):
        f=self.f
        b=(f.m-1).bit_length()
        layers={f.steps.index(key):key for key in requests}
        data=requests
        for level in range(b):
            dest={key:tuple(array('I',[0])*f.m for _ in vectors) for key,vectors in data.items()}
            def select(h,r,member):
                return (h in layers and member%3==0
                        and r==len(f.prefix[h])+1+2*(b-level))
            half=(f.m>>level)//2
            for h,member,stream,width in self.scan(select):
                a=(member//3) % (1<<level)
                assert width==2*half
                pos=[a*half,(a+(1<<level))*half]
                key=layers[h]
                for j,bit in enumerate(stream):
                    high=1-bit
                    for source,out in zip(data[key],dest[key]):
                        out[pos[high]]=source[a*width+j]
                    pos[high]+=1
            data=dest
        return data

    def checksum(self):
        v,u=self.masks()
        return self.f.evaluate(v,u,self.transport)
