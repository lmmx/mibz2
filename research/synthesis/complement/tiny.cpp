#include "program.hpp"
#include <random>
using namespace rest;
using std::cout;
int main(){
    int all=0,simple=0,periodic=0,errors=0,cuts=0,total=0;
    auto check=[&](const Column& c){
        ++all;
        int d=0;for(auto& a:c.runs)d=std::gcd(d,a.len);
        Bytes l;for(auto& a:c.runs)l.insert(l.end(),a.len/d,Byte(a.symbol));
        auto y=diag::from(l,c.primary/d);
        if(diag::Dense(y).period!=y.n)return;
        auto oracle=diag::Dense(c);
        assert(oracle.period==y.n);
        if(d==1)++simple;else ++periodic;
        auto expected=oracle.scalar(c.primary);
        errors+=!expected;
        Order a;a.load(y);
        std::set<int> hs{1};
        for(auto t:a.e)hs.insert(t.w);
        for(int k:hs){
            ++cuts;
            Builder u(a);u.build((cuts%2)==0,k);
            Residual r(u,k);r.build();r.audit();
            for(int s:{0,1}){
                Program p;p.build(r,s);
                rest::Reader m;
                m.bind(p);m.links(r);
                auto complete=m.run(p,d);
                assert(complete==bool(expected));
                if(complete)assert(m.answer==*expected);
                ++total;
            }
        }
    };
    diag::synthetic(check);
    std::mt19937 rng(8128);
    for(int i=0;i<4000;i++){
        int m=1+rng()%40,repeated=2+rng()%10;
        Bytes y;int alph=2+rng()%4;
        for(int j=0;j<m;j++)y.push_back(rng()%alph);
        auto x=diag::encode(y);
        Bytes l;
        for(auto r:x.runs)l.insert(l.end(),repeated*r.len,Byte(r.symbol));
        check(diag::from(l,x.primary*repeated+rng()%repeated));
    }
    cout<<"tested "<<all<<" full "<<simple<<" repeated "<<periodic<<" unfinished "<<errors<<" cutoffs "<<cuts<<" programs "<<total<<"\n";
}
