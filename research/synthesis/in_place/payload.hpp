#pragma once
#include "masks.hpp"
namespace shuffle_group{
template<int W>struct Select:Table<W,3,WHOLE>{
    using Base=Table<W,3,WHOLE>;
    using Base::root;using Base::size;using Base::load;using Base::one;
    U action[size];
    template<bool Stats>void make(const Tree&t,Totals&f){
        Base::template build<Stats>(t,f);
        for(int i=0;i<size;i++){
            D v=root[i];Element e;
            for(unsigned j=0;j<(v>>30);j++){
                unsigned s=(v>>(6+8*j))&255;
                if(!e.accept(s,t.lengths[s]))break;
            }
            action[i]=e.data();
        }
    }
    inline bool single(U&reg,unsigned&pos,Writing&w)const{
        B c;B*p=&c;
        if(one(reg>>(64-W),reg>>(64-Max),p,pos,reg))return true;
        w.single(c);return false;
    }
    template<bool Stats> inline bool step(U&reg,unsigned&pos,Writing&w,unsigned&left,Totals&f)const{
        unsigned key=reg>>(64-W);
        U v=action[key];unsigned n=(v>>4)&3;
        if constexpr(Stats)f.steps++;
        if(__builtin_expect(!n,0)){
            if constexpr(Stats)f.slow++;
            left--;return single(reg,pos,w);
        }
        if constexpr(Stats){
            unsigned h=(v>>6)&3,extra=(v>>8)&15,k=(v>>12)&4095;
            f.empty+=!h;f.one+=h==1;f.two+=h==2;f.three+=h==3;f.fresh+=h!=0;
            f.lead+=extra>0;f.bridge+=extra>0&&h;f.work+=h;f.additions+=k%27>=12;
        }
        reg<<=(v&15);pos+=v&15;left-=n;w.put(v);
        return false;
    }
    template<bool Stats>bool scan(const B*b,unsigned&pos,Writing&w,unsigned left,Totals&f)const{
        while(left>=9){
            U reg=load(b,pos);
            if(step<Stats>(reg,pos,w,left,f)||step<Stats>(reg,pos,w,left,f)||step<Stats>(reg,pos,w,left,f))return true;
        }
        while(left>=3){U reg=load(b,pos);if(step<Stats>(reg,pos,w,left,f))return true;}
        while(left){
            if constexpr(Stats)f.tail++;
            U reg=load(b,pos);left--;if(single(reg,pos,w))return true;
        }
        return false;
    }
};
template<int W>struct Fast{
    Select<W> t[6];Totals f;
    template<bool Stats>Result run(const Block&x,D*z){
        Writing w;w.init(x.alpha,z);
        unsigned pos=x.pos.front();bool made[6]{};
        for(int i=0,j;i<int(x.which.size());i=j){
            int id=x.which[i];
            if(!made[id]){t[id].template make<Stats>(x.trees[id],f);made[id]=true;}
            j=i+1;while(j<int(x.which.size())&&x.which[j]==id)j++;
            if constexpr(Stats)f.groups++;
            if(t[id].template scan<Stats>(x.b.data(),pos,w,50*(j-i),f)){
                if constexpr(Stats)f.bits+=pos-x.pos.front();
                auto h=w.finish(z);return {h.first,h.second,pos};
            }
        }
        throw Incomplete{};
    }
};
}
