// Rank-order, post-wire conversion. Input checked by the driver.
// On an unmarked group, all seven identical high halves are a fast path.
using Half=std::uint16_t;
inline U physical(U x){return x+x/7;}
extern "C" U pack(BlockIR* state) {
    auto& b=*state;
    U used=0,shift=b.bits;
    while ((1u<<shift)<=physical(b.m-1))++shift;
    for(U x:b.anchors)b.e[x]|=tag;
    for(U i=0,y=0;i<b.m;i+=7,y+=8) {
        U n=b.m-i<7?b.m-i:7,w[7],different=0; w[0]=0;
        for(U j=0;j<n;++j) {
            U q=b.e[i+j];
            w[j]=physical(q&b.mask)|(((q&~tag)>>b.bits)<<shift)|(q&tag);
            different|=w[j]^w[0];
        }
        U high=(w[0]&~tag)>>15;
        if(different>=32768) {
            U best=0;
            for(U j=0;j<n;++j) {
                U count=0,key=(w[j]&~tag)>>15;
                for(U k=0;k<n;++k)count+=((w[k]&~tag)>>15)==key;
                if(count>best){best=count;high=key;}
            }
        }
        b.half[y+7]=Half(high);
        for(U j=0;j<n;++j) {
            if((w[j]>>15)==high)b.half[y+j]=Half(w[j]&32767);
            else {
                if(used==32768)return ~0U;
                b.half[y+j]=Half(32768+used);
                b.exceptions[used++]=w[j]&~tag;
            }
        }
    }
    for(U& x:b.anchors){b.e[x]&=~tag;x=physical(x);}
    b.bits=shift;b.mask=(1u<<shift)-1;
    return used;
}
inline U fetch(const BlockIR& b,U y){
    U v=b.half[y],hi=b.half[y|7];
    if(__builtin_expect(v>=32768,0))return b.exceptions[v&32767];
    return (hi<<15)|v;
}
