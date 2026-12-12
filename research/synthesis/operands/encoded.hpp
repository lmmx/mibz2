#pragma once
#include "state.hpp"
namespace receipt {
constexpr U high=0x8080808080808080ULL;
struct Packet{
    U enters,tokens;
    U at(const Operators &op,int i)const{
        return op.spell(enters>>(8*i),tokens>>(8*i));
    }
};
struct End {
    uint32_t stop;
    Byte book,keep;
    uint16_t extra;
};
inline U pack(X a,X b,X c,X d,X e,X f,X g,X h){
    X x=_mm_unpacklo_epi16(_mm_unpacklo_epi8(a,b),_mm_unpacklo_epi8(c,d));
    X y=_mm_unpacklo_epi16(_mm_unpacklo_epi8(e,f),_mm_unpacklo_epi8(g,h));
    return _mm_cvtsi128_si64(_mm_unpacklo_epi32(x,y));
}
inline X fetch(const Byte *b){
    return _mm_loadu_si128((const X*)b);
}
struct Machine : Operators {
    int h=0;
    // Ordinary and exceptional codes together for the exceptional step.
    int width=0,lower[21]{},from[21]{},limit[21]{},id[256]{},length[256]{},eob=0;
    __m256i table;
    void build(const Table &t,const Ceiling &z){
        h=z.h;
        width=t.width;
        eob=t.lengths.size()-1;
        int cur=0;
        for(int d=1;d<=width;d++){
            from[d]=cur;
            lower[d]=d>1?limit[d-1]*2:0;
            for(int j=0;j<=eob;j++)if(t.lengths[j]==d){
                length[j]=d;id[cur++]=j;
            }
            limit[d]=lower[d]+cur-from[d];
        }
        construct(z);
        Byte slot[32]{};
        for(int j=0;j<32;j++)slot[j]=charges.count[charges.key(j*8)];
        table=_mm256_loadu_si256((const __m256i*)slot);
        for(int j=0;j<256;j++){
            U v=U(j)*0x0101010101010101ULL;
            assert(population(v)==8*charges.count[j]);
        }
    }
    int exceptional(const Byte *base,int p)const{
        uint32_t u;
        memcpy(&u,base+(p>>3),4);
        u=__builtin_bswap32(u)<<(p&7);
        for(int d=1;d<=width;d++){
            int x=u>>(32-d);
            if(x<limit[d])return id[from[d]+x-lower[d]];
        }
        abort();
    }
    inline int population(U keys)const{
        X x=_mm_cvtsi64_si128(keys);
        X y=_mm_cvtsi64_si128(keys^high);
        __m256i v=_mm256_set_m128i(y,x);
        __m256i parts=_mm256_shuffle_epi8(table,v);
        X one=_mm_or_si128(_mm256_castsi256_si128(parts),_mm256_extracti128_si256(parts,1));
        return _mm_cvtsi128_si32(_mm_sad_epu8(one,_mm_setzero_si128()));
    }
    template<int i> inline X take(U bits,X &state)const{
        Byte k=bits>>(56-i*7);
        X dig=_mm_shuffle_epi8(fetch(give[k]),state);
        state=_mm_shuffle_epi8(fetch(next[k]),state);
        return dig;
    }
    inline int group(U bits,X &state,Packet &p,bool &stop)const {
        X before=state;
        X a=take<0>(bits,state),q=state;
        X b=take<1>(bits,state),r=state;
        X c=take<2>(bits,state),s=state;
        X d=take<3>(bits,state),t=state;
        X e=take<4>(bits,state),u=state;
        X f=take<5>(bits,state),v=state;
        X g=take<6>(bits,state),w=state;
        X h0=take<7>(bits,state);
        U ending=pack(q,r,s,t,u,v,w,state);
        U prev=__builtin_bswap64(_pdep_u64(_pext_u64(bits,0x8102040810204000ULL),high));
        p.enters=(((ending<<8)|Byte(_mm_cvtsi128_si32(before)))&~high)|prev;
        p.tokens=pack(a,b,c,d,e,f,g,h0);
        U bad=ending&high;
        stop=bad!=0;
        if(stop)p.tokens=_bzhi_u64(p.tokens,__builtin_ctzll(bad)+1);
        return population(p.tokens);
    }
    // Last known boundary, including the possibility that it is behind this
    // group. Find only the one tile containing the last *requested* hit.
    int at(const Packet &p,int count,int pos)const{
        if(!count)return pos-height[Byte(p.enters)];
        for(int i=0;i<8;i++){
            int c=charges.count[Byte(p.tokens>>(8*i))];
            if(count>c){count-=c;continue;}
            U word=p.at(*this,i);
            int y=pos+i*7-height[Byte(p.enters>>(8*i))];
            for(int j=0;j<count;j++,word>>=8)y+=length[Byte(word)];
            return y;
        }
        abort();
    }
};
struct Emit {
    vector<Packet> data;
    vector<End> end;
    int at=0,words=0;
    int escaped=0;
    void scan(const Byte *base,int pos,const Machine *books,const vector<Stretch>&r){
        data.clear();end.clear();
        at=pos;words=escaped=0;
        for(auto [book,k]:r){
            const Machine &m=books[book];
            X state=_mm_setzero_si128();
            int left=k;
            for(;;){
                Packet p;
                U bits;memcpy(&bits,base+((at-1)>>3),8);
                bits=__builtin_bswap64(bits)<<((at-1)&7);
                bool stopped;
                int n=m.group(bits,state,p,stopped);
                data.push_back(p);
                if(n<left&&!stopped){
                    at+=56;words+=n;left-=n;continue;
                }
                int take=min(left,n);
                at=m.at(p,take,at);
                left-=take;words+=take;
                int extra=256;
                if(left){
                    assert(stopped);
                    extra=m.exceptional(base,at);
                    at+=m.length[extra];left--;words++;escaped++;
                    assert(m.length[extra]>m.h||extra==m.eob);
                }
                end.push_back({uint32_t(data.size()),Byte(book),Byte(take),uint16_t(extra)});
                if(extra==m.eob)return;
                if(!left)break;
                state=_mm_setzero_si128();
            }
        }
        abort();
    }
    // Only the dictionary and packets, no coded bits, endpoints or selectors.
    int recover(const Machine *books,Byte *out)const{
        uint32_t i=0;
        Byte *p=out;
        for(auto edge:end){
            auto &m=books[edge.book];
            while(i<edge.stop){
                Byte *q=p;
                for(int j=0;j<8;j++){
                    U z=data[i].at(m,j);
                    memcpy(p,&z,8);
                    p+=z>>56;
                }
                if(++i==edge.stop){
                    assert(p-q>=edge.keep);
                    p=q+edge.keep;
                }
            }
            if(edge.extra!=256)*p++=edge.extra;
        }
        return p-out;
    }
};
} // namespace receipt
