#pragma once
#include "growing.hpp"
namespace yielding{
using namespace growing;
// Diagnostic. One whole MiB per lane known at the start. All
// complete backing pages (also the unused ones) are initialized.
struct Flat{
    Bytes data;
    static constexpr u page=1u<<20;
    u bound=0,used=0,split=0,piece=0,grown=0;
    void reset(u n,u k){
        assert(n<page&&k&&k<=8);
        used=bound=k;
        u extent=k*page+16;
        grown=0;
        if(data.size()<extent){grown=extent-data.size();data.resize(extent);}
    }
    void start(End&q,u j){q.base=j*page;q.left=page;}
    void fill(End&q,b a,u n){
        // The common raw and expanded bounds were checked in issue.
        q.left-=n;
        if(n==1)data[q.pos()]=a;
        else if(n)std::memset(data.data()+q.pos(),a,n);
    }
    void copy(End&q,u x,u n){
        q.left-=n;
        if(n)std::memcpy(data.data()+q.pos(),data.data()+x,n);
    }
    template<class F>void visit(u x,u n,F f)const{
        if(n)f(data.data()+x,n);
    }
    wide held()const{return data.capacity();}
};
using Pages=Walk<false>;
using Fixed=Walk<false,Flat::page,Flat>;
template<int Mode,class W>void run(W&w){
    static_assert(Mode>=0&&Mode<=3);
    if constexpr(Mode==0){
        w.run();
    }else{
        while(w.finished<w.jobs.size()){
            w.rounds++;assert(w.rounds<=4*w.m.n+1);
            for(auto&q:w.lane){
                if(q.head==inf&&w.next==w.jobs.size())continue;
                auto waits=w.waits;
                do{
                    w.tick(q);
                    if(q.head==inf||waits!=w.waits)break;
                    if constexpr(Mode!=3)if(q.k>=Machine::base){
                        if constexpr(Mode==2)__builtin_prefetch(w.m.widecode.data()+(q.k&65535),0,3);
                        break;
                    }
                }while(true);
            }
        }
        u h=0,raw=0;
        for(auto&q:w.lane){h+=q.h;raw+=q.raw;assert(q.stack.empty());}
        assert(h==w.size&&raw==w.m.n&&w.next==w.finished);
    }
}
}
