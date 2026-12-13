#pragma once
#include "probeproof.hpp"
namespace operationcount{
using namespace probeproof;
struct Shape{
    // Pieces between resets. A reset belongs to its next byte.
    V<u> reset,marks,sum;
    u n=0;
    struct State{
        const Shape&z;
        u length=0,ops=0;
        bool pending=false;
        void flush(){
            if(pending&&length%32){assert(ops);ops--;}
            length=0;pending=false;
        }
        void part(u lo,u hi){
            if(lo==hi)return;
            assert(lo<hi);
            u size=hi-lo;
            ops+=(length+size+31)/32-(length+31)/32;
            pending=false;
            for(auto p=std::lower_bound(z.marks.begin(),z.marks.end(),lo);
                p!=z.marks.end()&&*p<hi;p++){
                u q=(length+*p-lo)%32;
                ops-=q==0;ops+=q!=31;
                pending=*p+1==hi;
            }
            length+=size;
        }
        void append(u lo,u hi){
            assert(lo<=hi&&hi<=z.n);
            if(lo==hi)return;
            auto it=std::lower_bound(z.reset.begin(),z.reset.end(),lo);
            auto e=std::lower_bound(it,z.reset.end(),hi);
            if(it==e){part(lo,hi);return;}
            part(lo,*it);flush();
            auto last=e-1;
            ops+=z.sum[last-z.reset.begin()]-z.sum[it-z.reset.begin()];
            part(*last,hi);
        }
    };
    void compile(const Bytes&wide,const V<u>&counts){
        n=wide.size();reset.clear();reset.push_back(0);marks=counts;
        for(u j=1;j<marks.size();j++)assert(marks[j]>marks[j-1]+1);
        for(u i=0;i<n;){
            if(!wide[i]){i++;continue;}
            u a=i++;
            while(i<n&&wide[i])i++;
            if(i-a>=8){
                if(reset.back()!=a)reset.push_back(a);
                reset.push_back(i);
            }
        }
        if(reset.back()!=n)reset.push_back(n);
        State s{*this};sum.clear();sum.push_back(0);
        for(u j=1;j<reset.size();j++){
            s.part(reset[j-1],reset[j]);s.flush();sum.push_back(s.ops);
        }
    }
    void build(const Block&z,const Lap&l){
        Bytes flags(z.n),thick=late::colour(z.l);
        for(u x=0;x<z.n;x++)flags[l.when[x]]=thick[l.psi[x]];
        compile(flags,late::Collector::counts(l.raw,0,z.n));
    }
    u joined(const V<Twist>&chosen)const{
        V<std::pair<u,u>> points;
        for(auto&t:chosen){
            points.emplace_back(t.a,t.c);points.emplace_back(t.c,t.a);
        }
        std::sort(points.begin(),points.end());
        State s{*this};u y=0;
        for(u j=0;j<=points.size();j++){
            auto t=std::upper_bound(points.begin(),points.end(),std::make_pair(y,inf));
            s.append(y,t==points.end()?n:t->first);
            if(t==points.end()){assert(j==points.size());break;}
            auto u=std::lower_bound(points.begin(),points.end(),std::make_pair(t->second,0u));
            assert(u!=points.end()&&u->first==t->second);
            // The departure at this cut must not be tested again.
            y=u->first;

        }
        s.flush();return s.ops;
    }
};
}
