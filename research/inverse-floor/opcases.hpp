#pragma once
#include "operationcount.hpp"
namespace operationcount{
struct Exercise{
    std::mt19937 gen{5248635};
    u pick(u n){return gen()%n;}
    Shape s;
    late::Collector c;
    Frozen f;
    u count(const Bytes&v,const Bytes&w){
        c.start(f);c.one(f,v,w,0,v.size());c.done(f);c.seen.clear();
        return f.ops.size();
    }
    void all(){
        // A two-byte counterexample if the origin itself moves.
        // Its old artificial reset at zero would follow it.
        {
            Bytes letters{9,4},flags{0,0};
            s.compile(flags,{});
            Shape::State z{s};
            z.append(1,2);z.append(0,1);z.flush();
            assert(z.ops==2&&count(letters,flags)==1);
        }
        wide raw=0,alarms=0,seams=0;
        for(u i=0;i<12000;i++){
            Bytes v,w;
            u m=pick(200);
            for(u j=0;j<m;j++){
                b a=pick(256);
                if(!v.empty()&&a==v.back())a++;
                u n=pick(4)+1;
                v.insert(v.end(),n,a);
                if(n==4)v.push_back(pick(3)==0?0:pick(3)?pick(256):255);
            }
            while(w.size()<v.size()){
                b a=pick(3)?1:0;
                w.insert(w.end(),1+pick(40),a);
            }
            w.resize(v.size());
            auto marks=late::Collector::counts(v,0,v.size());
            auto ref=count(v,w);
            s.compile(w,marks);
            assert(s.sum.back()==ref);
            V<u> cuts{0};
            for(u y=4;y<v.size();y++)
                if(!w[y-1]&&!(v[y-1]&1)&&(v[y]&1)&&
                   (v[y-4]!=v[y-1]||v[y-3]!=v[y-1]||v[y-2]!=v[y-1]))cuts.push_back(y);
            cuts.push_back(v.size());
            V<u> order(cuts.size()-1);
            std::iota(order.begin(),order.end(),0u);
            for(u j=2;j+1<order.size();j++)std::swap(order[j],order[1+pick(j)]);
            Bytes r,t;
            Shape::State q{s};
            for(u j:order){
                u a=cuts[j],e=cuts[j+1];
                r.insert(r.end(),v.begin()+a,v.begin()+e);
                t.insert(t.end(),w.begin()+a,w.begin()+e);
                while(a<e){
                    auto d=std::min(e,a+1+pick(9));
                    q.append(a,d);seams++;a=d;
                }
            }
            q.flush();
            assert(q.ops==count(r,t));
            raw+=v.size();alarms+=marks.size();
        }
        std::cerr<<"12000 shape permutations raw "<<raw<<" counts "<<alarms<<" seams "<<seams<<'\n';
    }
};
}
