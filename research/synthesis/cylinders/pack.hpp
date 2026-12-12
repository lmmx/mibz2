#pragma once
#include "../lengths/source.hpp"
#include <immintrin.h>
namespace cyl {
using namespace codeword;
using U=uint64_t;
struct Report {
    long groups=0,slow=0,tail=0,additions=0,steps=0,bits=0,builds=0,slots=0,extra=0;
};
enum Policy {WHOLE,DEPOSIT,SHIFT,WIDE};
struct Leaf {
    unsigned char s,l,a;
    unsigned short index;
};
constexpr int Max=17;
// These readers support complete fixture trees through length 17 and
// alphabets with an end marker representable as a byte.
template<int B,int K,Policy P> struct Table {
    static_assert(1<=K&&K<=4&&B>=9&&B<=12);
    static_assert(P!=DEPOSIT||K<=3);
    using Word=std::conditional_t<P==WHOLE&&K<=3,uint32_t,U>;
    static constexpr int size=1<<B, low=Max-B;
    Word root[size];
    Leaf first[size];
    unsigned short sub[16384];
    int end;
    static constexpr bool small=K<=3&&(P==WHOLE||P==DEPOSIT);
    static Word encode(unsigned data,unsigned len,unsigned n,unsigned m) {
        assert(len<=Max&&m<=unsigned(low)&&n<=K);
        if constexpr(small) {
            Word q=len+(data<<6)+(n<<30);
            if constexpr(P==DEPOSIT) {
                unsigned mask=0;
                if(m) {
                    assert(n&&low<=7&&low-m<=6&&m<=8);
                    mask=((1u<<(low-m))-1)|(((1u<<m)-1)<<(6+8*(n-1)));
                }
                q+=U(mask)<<32;
            }
            return q;
        } else {
            // Count and variable shift share a field.
            unsigned ctl=64-B-m+(m<<8);
            return (U(data)<<32)+(ctl<<16)+(n<<8)+len;
        }
    }
    static unsigned count(Word w) {
        if constexpr(small)return unsigned(w)>>30;
        else return (unsigned(w)>>8)&7;
    }
    static unsigned payload(Word w,U reg) {
        if constexpr(P==DEPOSIT) {
            unsigned d=_pdep_u32(reg>>(64-Max),w>>32);
            return (unsigned(w)>>6)+(d>>6);
        } else if constexpr(P==SHIFT) {
            unsigned d=__builtin_ia32_bextr_u64(reg,w>>16);
            return unsigned(w>>32)+(d<<(((unsigned(w)>>5)-8)&31));
        } else if constexpr(small)return unsigned(w)>>6;
        else return unsigned(w>>32);
    }
    template<bool Stats> void build(const Tree& t,Report& f){
        end=t.end();
        if(end>255||*std::max_element(t.lengths.begin(),t.lengths.end())>Max||
           t.h.first[20]+t.h.count[20]!=(1<<20))throw Incomplete{};
        int next=0;
        for(int s:t.h.syms) {
            int l=t.lengths[s],v=t.codes[s],a=0;
            if constexpr(P==SHIFT||P==DEPOSIT) {
                for(int m=1;m<=std::min(low,l);m++){
                    int span=1<<m;
                    if(v&(span-1))break;
                    if(v+span>t.h.first[l]+t.h.count[l])break;
                    if(t.h.syms[t.h.base[l]+v-t.h.first[l]+span-1]!=s+span-1||s+span>end)break;
                    a=m;
                }
            }
            Leaf entry{Byte(s),Byte(l),Byte(a),0};
            if(l<=B) {
                int lo=v<<(B-l);
                std::fill_n(first+lo,1<<(B-l),entry);
            } else {
                int slot=v>>(l-B),at=((v<<(Max-l))&((1<<low)-1));
                if(at==0) {
                    if(next+(1<<low)>16384)throw Incomplete{};
                    entry.index=next;
                    first[slot]=entry;
                    next+=1<<low;
                }
                std::fill_n(sub+first[slot].index+at,1<<(Max-l),unsigned((s<<5)|l));
            }
        }
        if constexpr(Stats){++f.builds;f.slots+=size;f.extra+=next;}
        for(int u=0;u<size;u++) {
            int l=0,n=0,m=0;unsigned data=0;
            while(n<K&&l<B) {
                Leaf a=first[(u<<l)&(size-1)];
                int missing=std::max(0,l+a.l-B);
                if(a.s==end||missing>a.a)break;
                m=missing;
                data|=unsigned(a.s)<<(8*n);
                ++n;
                l+=a.l;
            }
            root[u]=encode(data,l,n,m);
        }
    }
    // Direct trusted bit-stream reader. Refill every three lookups, so
    // even two maximal shifts leave at least 23 bits of fresh input.
    static inline U load(const Byte* b,unsigned pos) {
        U r;std::memcpy(&r,b+(pos>>3),8);
        return __builtin_bswap64(r)<<(pos&7);
    }
    inline bool one(unsigned key,U q,Byte*& p,unsigned& pos,U& reg)const{
        Leaf a=first[key];unsigned v=a.s,l=a.l;
        if(l>B) {
            int z=sub[a.index+(unsigned(q)&((1u<<low)-1))];
            l=z&31;v=z>>5;
        }
        *p++=v;pos+=l;reg<<=l;
        return int(v)==end;
    }
    template<bool Stats> inline bool step(U& reg,Byte*& p,unsigned& pos,Report& f)const {
        unsigned key=reg>>(64-B);Word w=root[key];unsigned c=count(w);
        if constexpr(Stats)++f.steps;
        if(__builtin_expect(c!=0,1)) {
            unsigned out=payload(w,reg);
            unsigned d=w&31;
            if constexpr(Stats)f.additions+=d>B;
            reg<<=d;pos+=d;
            std::memcpy(p,&out,4);p+=c;
            return false;
        }
        if constexpr(Stats)++f.slow;
        return one(key,reg>>(64-Max),p,pos,reg);
    }
    template<bool Stats> bool scan(const Byte* b,Byte*& p,unsigned& pos,Byte* limit,Report& f)const{
        while(limit-p>=3*K) {
            U reg=load(b,pos);
            if(step<Stats>(reg,p,pos,f)||step<Stats>(reg,p,pos,f)||step<Stats>(reg,p,pos,f))return true;
        }
        while(limit-p>=K) {
            U reg=load(b,pos);if(step<Stats>(reg,p,pos,f))return true;
        }
        while(p<limit) {
            if constexpr(Stats)++f.tail;
            U reg=load(b,pos);
            if(one(reg>>(64-B),reg>>(64-Max),p,pos,reg))return true;
        }
        return false;
    }
};
template<int B,int K,Policy P> struct Decoder {
    Table<B,K,P> tables[6];Report f;
    template<bool Stats> std::pair<int,int> run(const Block& x,Byte* y) {
        unsigned pos=x.pos.front();
        bool made[6]{};
        Byte* p=y;
        for(int i=0,j;i<int(x.which.size());i=j){
            int id=x.which[i];
            if(!made[id]){
                tables[id].template build<Stats>(x.trees[id],f);made[id]=true;
            }
            j=i+1;while(j<int(x.which.size())&&x.which[j]==id)++j;
            if constexpr(Stats)++f.groups;
            if(tables[id].template scan<Stats>(x.b.data(),p,pos,y+50*j,f)) {
                if constexpr(Stats)f.bits+=pos-x.pos.front();
                return {pos,int(p-y)};
            }
        }
        throw Incomplete{};
    }
};
}
