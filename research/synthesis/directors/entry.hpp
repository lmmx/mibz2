#pragma once
#include "../cylinders/pack.hpp"
#include <algorithm>
namespace direct {
using namespace cyl;
using D=uint32_t;
using B=uint8_t;
// One word for an unfinished move. The dummy opening move starts
// with one implicit row, removed at presentation.
inline D digit(D state,D x){
    return D(state+(U(x)<<(31-__builtin_clz(state))));
}
inline D begin_move(unsigned r){return 256+r;}
inline D amount(D w){return w>>8;}
inline D rank(D w){return w&255;}
struct Group {
    D l=0,c=0,h=0,x=0,prev=0,ends[4]{256};
    void add(unsigned s,int len) {
        l+=len;++c;
        if(s<2){
            ends[h]=digit(ends[h],s+1);
        }else {
            ++h;ends[h]=begin_move(s-1);
        }
        x=(ends[0]>>8)-1;
    }
    U pack() const{
        assert(c<=3&&h<=c&&x<16&&l<16);
        // first 2 *closed* interior records. Final pending
        // record always at the high 16 bits.
        return U(l)|(U(c)<<4)|(U(h)<<6)|(U(x)<<8)|
               (U(ends[1])<<16)|(U(ends[2])<<32)|(U(h?ends[h]:0)<<48);
    }
};
struct Out {
    D *p;
    D pending=256;
    inline void single(unsigned s){
        if(s<2)pending=digit(pending,s+1);
        else {*p++=pending;pending=begin_move(s-1);}
    }
    template<bool Check> inline void put(U v) {
        unsigned h=(v>>6)&3;
        unsigned x=(v>>8)&15;
        D z=digit(pending,x);
        if constexpr(Check) {
            if(!pending||U(z)!=pending+(U(x)<<(31-__builtin_clz(pending))))throw Incomplete{};
        }
        p[0]=z;
        // The extra two words are dead when fewer than three
        // moves occur. Always give them addressable space.
        U inner=_pdep_u64(v>>16,0x0000ffff0000ffffULL);
        std::memcpy(p+1,&inner,8);
        p+=h;
        pending=h?D(v>>48):z;
    }
    inline std::pair<D*,D*> finish(D* start){
        *p++=pending;
        *start-=256;
        return {start+(*start==0),p};
    }
};
struct Totals: Report {
    U empty=0,one=0,two=0,three=0,lead=0,bridge=0,fresh=0,work=0;
};
// As for the matched reader, trusted input and ample output space.
template<int W> struct Lookup:Table<W,3,WHOLE>{
    using Base=Table<W,3,WHOLE>;
    using Base::root;using Base::first;using Base::size;using Base::end;using Base::load;using Base::one;
    U data[size];
    template<bool Stats> void make(const Tree& t,Totals& f){
        // Current transform includes construction of every base table.
        Base::template build<Stats>(t,f);
        for(int i=0;i<size;i++){
            D r=root[i],n=r>>30;
            Group a;
            for(D j=0;j<n;j++)a.add((r>>(6+8*j))&255,0);
            a.l=r&15;
            data[i]=a.pack();
        }
    }
    inline bool single(U& reg,unsigned& pos,Out& w)const{
        B c;B* p=&c;
        if(one(reg>>(64-W),reg>>(64-Max),p,pos,reg))return true;
        w.single(c);return false;
    }
    template<bool Stats> inline bool step(U& reg,unsigned& pos,Out& w,unsigned& rem,Totals& f)const{
        unsigned k=reg>>(64-W);
        U v=data[k];unsigned n=(v>>4)&3;
        if constexpr(Stats)++f.steps;
        if(__builtin_expect(!n,0)){
            if constexpr(Stats)++f.slow;
            --rem;return single(reg,pos,w);
        }
        if constexpr(Stats){
            unsigned h=(v>>6)&3;
            f.lead+=((v>>8)&15)>0;
            f.empty+=h==0;f.one+=h==1;f.two+=h==2;f.three+=h==3;
            f.bridge+=h&&((v>>8)&15);f.fresh+=h>0;f.work+=h;
        }
        reg<<=(v&15);
        pos+=v&15;
        rem-=n;
        w.put<Stats>(v);
        return false;
    }
    template<bool Stats> bool scan(const B* b,unsigned& pos,Out& w,unsigned rem,Totals& f)const{
        while(rem>=9){
            U reg=load(b,pos);
            if(step<Stats>(reg,pos,w,rem,f)||step<Stats>(reg,pos,w,rem,f)||step<Stats>(reg,pos,w,rem,f))return true;
        }
        while(rem>=3){U reg=load(b,pos);if(step<Stats>(reg,pos,w,rem,f))return true;}
        while(rem){
            if constexpr(Stats)++f.tail;
            U reg=load(b,pos);--rem;
            if(single(reg,pos,w))return true;
        }
        return false;
    }
};
struct Result {D* first;D* last;unsigned pos;};
template<int W>struct Pack{
    Lookup<W> tables[6];Totals f;
    template<bool Stats> Result run(const Block& x,D* z){
        unsigned pos=x.pos.front();Out o{z};
        bool made[6]{};
        for(int i=0,j;i<int(x.which.size());i=j){
            int id=x.which[i];
            if(!made[id]){
                tables[id].template make<Stats>(x.trees[id],f);made[id]=true;
            }
            j=i+1;while(j<int(x.which.size())&&x.which[j]==id)++j;
            if constexpr(Stats)++f.groups;
            if(tables[id].template scan<Stats>(x.b.data(),pos,o,50*(j-i),f)){
                auto a=o.finish(z);
                if constexpr(Stats)f.bits+=pos-x.pos.front();
                return {a.first,a.second,pos};
            }
        }
        throw Incomplete{};
    }
};
} // direct
