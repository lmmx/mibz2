using Half=std::uint16_t;
inline U physical(U x){return x+x/7;}
struct Band { U lo,n,code; };
struct Pending { U v[7], count; };
struct Formation {
    const Band* bands; const U* targets; U nb,codes;
    std::uint16_t* index; Pending* pending; U* free_ids;
    U cap, escape_cap, used, allocated, free_count, peak, fragments, complete;
};
#ifndef TOUCH
#define TOUCH(region,offset) ((void)0)
#endif
inline U fetch(const BlockIR& b,U y){
    U v=b.half[y],hi=b.half[y|7];
    if(__builtin_expect(v>=32768,0))return b.exceptions[v&32767];
    return (hi<<15)|v;
}
extern "C" void ordinary_form(BlockIR* state,Formation* f) {
    auto& b=*state;
    for(U i=0;i<f->nb;++i) {
        TOUCH(4,i*sizeof(Band)); TOUCH(4,i*sizeof(Band)+sizeof(Band)-1); auto a=f->bands[i];
        for(U x=a.lo;x<a.lo+a.n;++x) {
            TOUCH(5,x*4); TOUCH(0,x*4);
            b.e[x]=(a.code<<b.bits)|f->targets[x];
        }
    }
}
static bool group(BlockIR& b,Formation& f,U g,U n,U* w) {
    for(U anchor:b.anchors)if(anchor>=g*7 && anchor<g*7+n)w[anchor-g*7]|=tag;
    U high=(w[0]&~tag)>>15,different=0;
    for(U j=1;j<n;++j)different|=(w[j]^w[0])&~tag;
    if(different>=32768) {
        U best=0;
        for(U j=0;j<n;++j) {
            U votes=0,key=(w[j]&~tag)>>15;
            for(U k=0;k<n;++k)votes+=((w[k]&~tag)>>15)==key;
            if(votes>best){best=votes;high=key;}
        }
    }
    TOUCH(0,(g*8+7)*2); b.half[g*8+7]=Half(high);
    for(U j=0;j<n;++j) {
        TOUCH(0,(g*8+j)*2);
        if((w[j]>>15)==high)b.half[g*8+j]=Half(w[j]&32767);
        else {
            if(f.used==f.escape_cap)return false;
            b.half[g*8+j]=Half(32768+f.used);
            TOUCH(1,f.used*4); b.exceptions[f.used++]=w[j]&~tag;
        }
    }
    ++f.complete;return true;
}
extern "C" bool direct_form(BlockIR* state,Formation* fp) {
    auto& b=*state; auto& f=*fp;
    f.used=f.allocated=f.free_count=f.peak=f.fragments=f.complete=0;
    U shift=15,groups=(b.m+6)/7;
    while(shift<31 && (1u<<shift)<=physical(b.m-1))++shift;
    if(shift==31 || f.codes>(tag>>shift))return false;
    for(U g=0;g<groups;++g){TOUCH(2,g*2);f.index[g]=0;}
    for(U i=0;i<f.nb;++i) {
        TOUCH(4,i*sizeof(Band)); TOUCH(4,i*sizeof(Band)+sizeof(Band)-1);auto a=f.bands[i];
        for(U lo=a.lo;lo<a.lo+a.n;) {
            U g=lo/7,start=g*7,n=b.m-start<7?b.m-start:7;
            U end=a.lo+a.n<start+n?a.lo+a.n:start+n;
            U local[7],*w=local,id=0; bool split=lo!=start || end!=start+n;
            if(split) {
                ++f.fragments;TOUCH(2,g*2);
                if(!f.index[g]) {
                    if(f.free_count){--f.free_count;TOUCH(3,f.free_count*4);id=f.free_ids[f.free_count];}
                    else {if(f.allocated==f.cap)return false;id=f.allocated++;}
                    f.index[g]=Half(id+1);TOUCH(2,g*2);
                    f.pending[id].count=0;TOUCH(6,id*32+28);
                    U live=f.allocated-f.free_count;if(live>f.peak)f.peak=live;
                } else id=f.index[g]-1;
                w=f.pending[id].v;
            }
            for(U x=lo;x<end;++x) {
                TOUCH(5,x*4); U v=physical(f.targets[x])|(a.code<<shift);
                w[x-start]=v;if(split)TOUCH(6,id*32+(x-start)*4);else TOUCH(7,(x-start)*4);
            }
            bool ready=!split;
            if(split){TOUCH(6,id*32+28);f.pending[id].count+=end-lo;ready=f.pending[id].count==n;}
            if(ready) {
                for(U j=0;j<n;++j){if(split)TOUCH(6,id*32+j*4);else TOUCH(7,j*4);}
                if(!group(b,f,g,n,w))return false;
                if(split){TOUCH(3,f.free_count*4);f.free_ids[f.free_count++]=id;}
            }
            lo=end;
        }
    }
    for(U& x:b.anchors)x=physical(x);
    b.bits=shift;b.mask=(1u<<shift)-1;return true;
}
