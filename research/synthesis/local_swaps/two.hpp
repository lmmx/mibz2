#pragma once
#include "switch.hpp"
#include <immintrin.h>
namespace wiring {
using H=uint16_t;
struct Pair{int u,d;};
struct alignas(16) Page{
    alignas(16) Byte plane[8][16]{};
    void set(int i,W v){for(int j=0;j<8;++j)plane[j][i]=Byte(v>>(j*8));}
    void load(W*out,U mask)const;
};
// A left endpoint in each adjacent matching, exchanged if its bit is set.
inline __m128i switches(H m){
    assert(!(m&(m<<1))&&m<32768);
    const __m128i bit=_mm_setr_epi8(1,2,4,8,16,32,64,-128,1,2,4,8,16,32,64,-128);
    const __m128i idx=_mm_setr_epi8(0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15);
    auto x=_mm_shuffle_epi8(_mm_cvtsi32_si128(m),_mm_set_epi64x(0x0101010101010101LL,0));
    auto b=_mm_cmpeq_epi8(_mm_and_si128(x,bit),bit); // left=-1
    return _mm_add_epi8(idx,_mm_sub_epi8(_mm_slli_si128(b,1),b));
}
inline void Page::load(W*out,U mask)const{
    auto d=switches(H(mask>>16));
    auto y=_mm_shuffle_epi8(switches(H(mask)),d);
    __m128i p[8],h[8],r[8];
    for(int i=0;i<8;i++)
        p[i]=_mm_shuffle_epi8(_mm_load_si128((const __m128i*)plane[i]),i<2?d:y);
    // Two literal byte planes and six destination-side planes.
    for(int i=0;i<8;i+=2){
        h[i]=_mm_unpacklo_epi8(p[i],p[i+1]);h[i+1]=_mm_unpackhi_epi8(p[i],p[i+1]);
    }
    for(int i=0;i<8;i+=4)for(int j=0;j<2;j++){
        r[i+2*j]=_mm_unpacklo_epi16(h[i+j],h[i+2+j]);
        r[i+2*j+1]=_mm_unpackhi_epi16(h[i+j],h[i+2+j]);
    }
    for(int i=0;i<4;i++){
        _mm_storeu_si128((__m128i*)(out+4*i),_mm_unpacklo_epi32(r[i],r[i+4]));
        _mm_storeu_si128((__m128i*)(out+4*i+2),_mm_unpackhi_epi32(r[i],r[i+4]));
    }
}
struct PairPlan{
    V name,j;
    vector<Pair> bit;
    V selected;
    vector<Page> program;
    Bytes skip;
    int entry=0,used=0,chains=0,rings=0,rawmax=0,charge=0;
    template<class Read>void build(const Public&g,const Graph&graph,Read reveal){
        skip=graph.cut(16,rings,rawmax,charge,true);
        // The only calls for orientation at compilation.
        j=g.base;selected.clear();bit.clear();
        for(int k=0;k<g.count();++k)if(skip[k]){
            if(reveal(k))std::swap(j[g.sw[k].x],j[g.sw[k].y]);
        }else selected.push_back(k);
        used=chains=0;name.assign(g.size(),-1);
        graph.parts(skip,[&](const V&p,const V&,bool cycle){
            assert(!cycle&&!p.empty()&&p.size()<=16);++chains;
            if(int(p.size())+(used&15)>16)used=(used+15)&~15;
            for(int x:p)name[x]=used++;
        });
        program.assign((used+15)/16,Page{});
        entry=name[j[g.start]];
        for(int i=0;i<g.size();i++){
            int k=name[i],a=g.incoming[i],b=g.incoming[j[i]];
            assert(a>=0&&b>=0&&a<65536&&b<65536&&k>=0);
            program[k/16].set(k%16,W(a)|(W(b)<<16)|(W(name[j[j[i]]])<<32));
        }
        for(int k:selected){
            auto pair=[&](Edge e){
                int l=name[e.x],r=name[e.y];
                assert(std::abs(r-l)==1&&r/16==l/16);
                return std::min(l,r);
            };
            bit.push_back({pair(graph.edges[k*2]),pair(graph.edges[k*2+1])});
        }
    }
    template<class Read>void compile(Read later,vector<U>&masks,vector<W>&out)const{
        masks.assign(program.size(),0);
        // No data-dependent destination discoveries. Two indexed bit
        // contributions still necessary for this delivery.
        for(int k=0;k<int(bit.size());k++){
            Pair z=bit[k];U f=later(selected[k]);assert(f<=1);
            masks[z.u/16]|=f<<(z.u&15);
            masks[z.d/16]|=f<<(16+(z.d&15));
        }
        out.resize(16*program.size());
        for(int i=0;i<int(program.size());++i)program[i].load(out.data()+i*16,masks[i]);
    }
    void audit(const Public&g,const Bytes&f,const vector<W>&out)const{
        V p=g.circuit(f);
        for(int s=0;s<g.size();++s){
            int t=p[s],u=p[t];W v=out.at(name[j[s]]);
            assert(H(v)==g.incoming[t]&&H(v>>16)==g.incoming[u]&&int(v>>32)==name[j[u]]);
        }
    }
};
struct Quotient{
    V p;
    UF d;
    vector<Edge> a;
    Quotient(const Public&g,const V&base,const Bytes&active):p(base),d(g.size()){
        for(int i=0;i<g.count();++i)if(active[i])a.push_back(g.sw[i]);
    }
    void step(){for(auto&z:a){z={p[z.x],p[z.y]};d.merge(z.x,z.y);}}
};
}
