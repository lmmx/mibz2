#pragma once
#include "operationcount.hpp"
namespace samegaps{
using namespace operationcount;
struct Window{
    u index,prefix,suffix,marks;
};
struct Price{
    Window first,second;
    bool clean,distinct,front,tail,phase;
    int delta;
    bool equal()const{return front||tail;}
    bool eligible(u mode)const{
        if(!mode)return true;
        if(!clean||!distinct)return false;
        switch(mode){
            case 1:return true;
            case 2:return !delta;
            case 3:return phase;
            case 4:return equal();
            case 5:return front;
            case 6:return tail;
            case 7:return delta<0;
            case 8:return delta>0;
            default:assert(false);return false;
        }
    }
};
struct Ledger{
    Shape shape;
    V<u> counts,banned;
    u clock=0;
    void bind(const Block&z,const Lap&l){
        shape.build(z,l);auto&reset=shape.reset;
        counts.assign(reset.size()-1,0);banned.assign(reset.size()-1,0);
        for(u x:shape.marks)counts[std::upper_bound(reset.begin(),reset.end(),x)-reset.begin()-1]++;
        clock=1;
    }
    Window role(u d)const{
        auto&r=shape.reset;
        auto it=std::lower_bound(r.begin(),r.end(),d);
        assert(it!=r.end()&&it!=r.begin());
        u j=it-r.begin()-1;
        return {j,d-r[j],*it-d,counts[j]};
    }
    Price eval(const Twist&t)const{
        auto q=role(t.a),y=role(t.c);
        int a=q.prefix,b=q.suffix,c=y.prefix,d=y.suffix;
        auto cost=[](int l,int r){return (l+r+31)/32;};
        int change=cost(a,d)+cost(c,b)-cost(a,b)-cost(c,d);
        assert(change>=-1&&change<=1);
        bool phase=!(u(a-c)&31)||!(u(b-d)&31);
        assert(!phase||!change);
        return {q,y,!(q.marks||y.marks),q.index!=y.index,a==c,b==d,phase,change};
    }
    bool allow(const Price&p)const{
        return banned[p.first.index]!=clock&&banned[p.second.index]!=clock;
    }
    void reserve(const Price&p){
        banned[p.first.index]=banned[p.second.index]=clock;
    }
    void clear(){assert(++clock);}
};
}
