#pragma once
#include "room.hpp"
namespace carrier{
using namespace room;
// Headers through 152 inclusive store all pairs of length cuts
// for a 16-entry common prefix. Incomplete lines pad by length 3.
inline u before(u a){return a*(35-a)/2;}
inline u cuts(u a,u b){assert(a+b<=16);return before(a)+b;}
inline u length(u t,u slot){
    assert(t<=152&&slot<16);u a=0;
    while(before(a+1)<=t)a++;
    return 1+(slot>=a)+(slot>=a+t-before(a));
}
struct Unit{
    u id,d,word;
    u high(u width)const{return word>>(8*(3-width));}
};
struct Group{
    u k=0;Unit a[16];
    void push(Unit x){assert(x.d&&x.d<=3&&x.word<1u<<24&&k<16);a[k++]=x;}
    // Stable groupings keep the length-constant sublists monotone.
    void order(){
        Unit t[16];u j=0;
        for(u d=1;d<=3;d++)for(u h=0;h<k;h++)if(a[h].d==d)t[j++]=a[h];
        assert(j==k);std::copy_n(t,k,a);
    }
    // Find the longest prefix, of width at most three, consistent
    // with every observation truncated to that prefix width.
    u common(u&v)const{
        u lo=0,hi=(1u<<24)-1;
        for(u j=0;j<k;j++){
            auto&x=a[j];u m=(1u<<(8*(3-x.d)))-1;
            lo=std::max(lo,x.word&~m);hi=std::min(hi,x.word|m);
        }
        v=lo;if(lo<=hi)return 3;
        if((lo>>8)==(hi>>8))return 2;
        return (lo>>16)==(hi>>16);
    }
};
struct alignas(64) Slot{
    u a[16];
    void top(u word){
        for(auto&x:a){assert(!(x>>30));x|=(word&3)<<30;word>>=2;}
    }
    u header()const{
        u word=0;for(u j=0;j<16;j++)word|=(a[j]>>30)<<(2*j);
        return word;
    }
};
static_assert(sizeof(Slot)==64);
// First 32 free bits at the top of each entry. Then 30 bits for
// each vacant slot in order, skipping the occupied address fields.
struct Put{
    u&hdr;Slot&s;u pos=0;
    void add(u v,u bits){
        assert(bits<=24&&v<(1u<<bits));
        while(bits){
            u j=pos/30,r=pos%30,w=std::min(bits,30-r);
            assert(j<16);
            s.a[j]|=(v&((1u<<w)-1))<<r;pos+=w;bits-=w;v>>=w;
        }
    }
    u rem=16;
    void send(u v,u bits){
        auto w=std::min(bits,rem);
        if(w){hdr|=(v&((1u<<w)-1))<<(32-rem);v>>=w;rem-=w;}
        add(v,bits-w);
    }
};
struct Get{
    u hdr;const Slot&s;u pos;
    u rem=16;
    u read(u bits){
        u w=std::min(bits,rem);
        u v=w?(hdr>>(32-rem))&((1u<<w)-1):0;
        rem-=w;bits-=w;
        while(bits){
            u j=pos/30,r=pos%30,t=std::min(bits,30-r);
            assert(j<16);
            v|=((s.a[j]>>r)&((1u<<t)-1))<<w;
            w+=t;pos+=t;bits-=t;
        }
        return v;
    }
};
struct Code{
    u tag=0,c=0,first=0,second=0,prefix=0;
    bool mono=false,rle=false;
    bool fit(const Group&g){
        assert(g.k);
        first=second=0;
        for(u j=0;j<g.k;j++){first+=g.a[j].d==1;second+=g.a[j].d==2;}
        prefix=g.common(c);mono=prefix==3;
        if(mono){tag=cuts(first,second);return true;}
        if(g.k==16)return false;
        u raw=prefix*8,compact=raw;
        for(u j=0;j<g.k;j++){
            auto&x=g.a[j];if(x.d<=prefix)continue;
            auto bits=8*(x.d-prefix);raw+=bits;
            bool later=j&&x.d==g.a[j-1].d;
            compact+=later;
            if(!later||x.high(x.d)!=g.a[j-1].high(x.d))compact+=bits;
        }
        rle=compact<raw;
        // 6 conventions times 15 possible occupancies = 90 codes.
        tag=153+15*(prefix+3*rle)+(g.k-1);
        return std::min(raw,compact)<=16+30*(16-g.k);
    }
    void store(const Group&g,Slot&s)const{
        if(mono){s.top((c<<8)|tag);return;}
        u h=tag|(first<<8)|(second<<12);
        Put p{h,s,30*g.k};
        p.send(c>>(8*(3-prefix)),8*prefix);
        for(u j=0;j<g.k;j++){
            auto&x=g.a[j];if(x.d<=prefix)continue;
            if(rle&&j&&x.d==g.a[j-1].d){
                u diff=x.high(x.d)!=g.a[j-1].high(x.d);
                p.send(diff,1);if(!diff)continue;
            }
            auto bits=8*(x.d-prefix);p.send(x.high(x.d)&((1u<<bits)-1),bits);
        }
        s.top(h);
    }
    static Unit read(const Slot&s,u j){
        auto h=s.header(),tag=h&255;
        if(tag<=152)return {j,length(tag,j),h>>8};
        auto k=(tag-153)%15+1,mode=(tag-153)/15;
        assert(mode<6&&j<k);
        u a=(h>>8)&15,b=(h>>12)&15;
        auto len=[&](u i)->u{return 1+(i>=a)+(i>=a+b);};
        u prefix=mode%3,d=len(j);
        Get p{h,s,30*k};u v=p.read(8*prefix)<<(8*(3-prefix));
        if(d<=prefix)return {j,d,v};
        u suffix=0;
        for(u i=0;i<=j;i++){
            auto m=len(i);if(m<=prefix)continue;
            if(mode<3||!i||len(i-1)!=m||p.read(1))
                suffix=p.read(8*(m-prefix))<<(8*(3-m));
        }
        return {j,d,v|suffix};
    }
};
// Prefer moving the fewest positions. Preserve both resulting
// groups' lexical order before grouping by length.
inline u split(const Group&g,Group&left,Group&right){
    left=g;left.order();right.k=0;
    Code c;if(c.fit(left))return 0;
    assert(g.k>=10);
    for(u d=1;d<=g.k/2;d++)for(bool front:{false,true}){
        left.k=right.k=0;
        for(u j=0;j<g.k;j++)((front?j<d:j>=g.k-d)?right:left).push(g.a[j]);
        left.order();right.order();
        if(c.fit(left)){assert(c.fit(right));return d;}
    }
    std::abort();
}
}
