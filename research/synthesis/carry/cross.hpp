#pragma once
#include "../quotient/states.hpp"
#include <iostream>
namespace cut {
using namespace acts;
using V=vector<int>;using U=unsigned;using W=uint64_t;using L=long long;
static constexpr int K=8,N=1<<K;
struct Action {
    int state,at,count;
    bool end()const{return state<0;}
};
struct Model {
    const Tree&t;Trie f;
    V depth;
    explicit Model(const Tree&r):t(r),f(t){
        depth.resize(f.child.size());
        for(int i=0;i<int(depth.size());++i)for(int j:f.child[i])if(j>=0)depth[j]=depth[i]+1;
    }
    inline Action add(Action a,int b,int pos)const{
        if(a.end())return a;
        int s=f.child[a.state][b];
        if(s>=0)a.state=s;
        else{
            a.at=pos;++a.count;
            a.state=(~s==t.end())?-1:0;
        }
        return a;
    }
    Action low(int s,int key,int k=K)const{
        Action a{s,s==-1?0:-depth[s],0};
        for(int i=1;i<=k;++i)a=add(a,key>>(k-i)&1,i);
        return a;
    }
    vector<Action> high(int h)const{
        vector<Action>a(1<<h);a[0]={0,0,0};
        for(int i=1;i<=h;i++)for(int j=(1<<(i-1))-1;j>=0;--j){
            auto u=a[j];
            a[2*j]=add(u,0,i);a[2*j+1]=add(u,1,i);
        }
        return a;
    }
};
template<class T>struct Intern{
    std::map<T,int>ids;
    int size()const{return ids.size();}
    int operator()(const T&x){return ids.emplace(x,size()).first->second;}
};
using Byte=uint8_t;
struct Row {
    int a0,n0,v,z,d,m,p;
};
struct Low {
    vector<Row> r;
    explicit Low(const Model&f){
        // Entry 0 is absorbing EOB, others represent a possible
        // partially read code. No actual H prefix or suffix grants.
        Intern<array<Byte,N>> w,flag,both;
        Intern<array<uint16_t,N>> clock;
        Intern<array<U,N>> mask;
        for(int s=-1;s<int(f.depth.size());s++){
            array<Byte,N> a{},b{},e{};
            array<uint16_t,N> c{};array<U,N>u{};
            auto base=f.low(s,0);
            for(int y=0;y<N;y++){
                auto v=f.low(s,y);
                int x=v.at-base.at,q=v.count-base.count;
                assert(-32<=x&&x<32&&-16<=q&&q<16);
                a[y]=x+32;b[y]=a[y]+64*v.end();
                e[y]=q+16+32*v.end();
                c[y]=b[y]+128*(q+16);
                // All leaf addresses in the low part and the terminal.
                Action r{s,s==-1?0:-f.depth[s],0};U p=0;
                for(int i=1;i<=K;++i){
                    auto z=f.add(r,y>>(K-i)&1,i);
                    if(z.count!=r.count)p|=1u<<(i-1);
                    r=z;
                }
                u[y]=p+(1u<<K)*r.end();
            }
            r.push_back({base.at,base.count,w(a),flag(b),both(e),clock(c),mask(u)});
        }
    }
};
struct Keys{
    using P=std::pair<int,int>;
    using T=array<int,3>;
    Intern<T> full;
    Intern<P> shift,now,early;
    Intern<T> all;
    Intern<int> quotient,add,split,clocks;
    V index,x,y,z;
    explicit Keys(const vector<Action>&a,const Low&b,int h){
        for(auto s:a){
            auto q=b.r.at(s.state+1);
            int k=s.end()?s.at:q.a0+h;
            full({q.m,k,s.count+q.n0});
            index.push_back(shift({q.m,k}));
            x.push_back(now({q.z,k}));
            y.push_back(early({q.v,k}));
            z.push_back(quotient(q.m));
            add(q.z);split(q.v);clocks(q.d);
            all({q.p,q.z,k});
        }
    }
};
inline int bits(U x){return x>1?32-__builtin_clz(x-1):0;}
inline int contexts(const V&id,int j){
    vector<std::set<int>>groups(1<<j);
    for(U a=0;a<id.size();++a)groups[a&((1<<j)-1)].insert(id[a]);
    int m=0;for(auto&v:groups)m=std::max(m,int(v.size()));
    return m;
}
}
