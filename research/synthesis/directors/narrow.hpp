#pragma once
#include "entry.hpp"
namespace direct {
// A 32-bit entry. Cap positive moves at two. The canonical alphabet
// here has <=128 names. For rank<<0 and width<<7 a complete partial
// word in such an entry uses at most ten bits. The initial dummy has
// the same form. Shape [4 shift,2 symbols,2 moves,4 head,10,10].
template<int W> struct Slim:Table<W,3,WHOLE>{
    using Base=Table<W,3,WHOLE>;
    using Base::root;using Base::first;using Base::size;using Base::end;using Base::load;using Base::one;
    template<bool Stats> void make(const Tree& t,Totals& f){
        Base::template build<Stats>(t,f);
        if(end>129)throw Incomplete{};
        for(int i=0;i<size;i++){
            D r=root[i],n=r>>30;
            Group a;
            for(D j=0;j<n;j++){
                unsigned s=(r>>(6+8*j))&255;
                if(a.h==2&&s>=2)break;
                a.add(s,t.lengths[s]);
            }
            auto low=[](D x){return rank(x)|(amount(x)<<7);};
            D y=low(a.ends[1]),z=a.h?low(a.ends[a.h]):0;
            assert(y<1024&&z<1024);
            root[i]=a.l|(a.c<<4)|(a.h<<6)|(a.x<<8)|(y<<12)|(z<<22);
        }
    }
    inline bool single(U& reg,unsigned& pos,D*& p,D& v)const {
        B c;B* q=&c;
        if(one(reg>>(64-W),reg>>(64-Max),q,pos,reg))return true;
        if(c<2)v=digit(v,c+1);
        else {*p++=v;v=128+c-1;}
        return false;
    }
    template<bool Stats> inline bool step(U& reg,unsigned& pos,D*& p,D& v,unsigned& rem,Totals& f)const{
        D a=root[reg>>(64-W)],n=(a>>4)&3;
        if constexpr(Stats)++f.steps;
        if(__builtin_expect(!n,0)){
            if constexpr(Stats)++f.slow;
            --rem;return single(reg,pos,p,v);
        }
        reg<<=(a&15);
        pos+=a&15;
        rem-=n;
        D h=(a>>6)&3,x=(a>>8)&15;
        if constexpr(Stats){
            f.lead+=x>0;
            f.empty+=h==0;f.one+=h==1;f.two+=h==2;f.three+=h==3;
            f.bridge+=h&&x;f.fresh+=h>0;f.work+=h;
        }
        D z=digit(v,x);
        // Overshoot up to two dead words is allowed. Top bits
        // of the second dword must be clear when h is two.
        U out=(U((a>>12)&1023)<<32)|z;
        std::memcpy(p,&out,8);
        v=h?a>>22:z;
        p+=h;
        return false;
    }
    template<bool Stats> bool scan(const B* b,unsigned& pos,D*& p,D& v,unsigned rem,Totals& f)const{
        while(rem>=9){
            U reg=load(b,pos);
            if(step<Stats>(reg,pos,p,v,rem,f)||step<Stats>(reg,pos,p,v,rem,f)||step<Stats>(reg,pos,p,v,rem,f))return true;
        }
        while(rem>=3){U reg=load(b,pos);if(step<Stats>(reg,pos,p,v,rem,f))return true;}
        while(rem){
            if constexpr(Stats)++f.tail;
            U reg=load(b,pos);--rem;
            if(single(reg,pos,p,v))return true;
        }
        return false;
    }
};
template<int W,bool Present=true>struct Narrow{
    Slim<W> tables[6];Totals f;
    template<bool Stats> Result run(const Block& x,D* z){
        unsigned pos=x.pos.front();D* p=z;D v=128;
        bool made[6]{};
        for(int i=0,j;i<int(x.which.size());i=j){
            int id=x.which[i];
            if(!made[id]){
                tables[id].template make<Stats>(x.trees[id],f);made[id]=true;
            }
            j=i+1;while(j<int(x.which.size())&&x.which[j]==id)++j;
            if constexpr(Stats)++f.groups;
            if(tables[id].template scan<Stats>(x.b.data(),pos,p,v,50*(j-i),f)){
                *p++=v;
                *z-=128;z+=*z==0;
                if constexpr(Stats)f.bits+=pos-x.pos.front();
                if constexpr(Present){
                    for(D* r=z;r<p;r++)*r+=*r&~127u;
                }
                return {z,p,pos};
            }
        }
        throw Incomplete{};
    }
};
}
