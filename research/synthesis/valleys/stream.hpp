#pragma once
#include "../couples/geometry.hpp"
#include <iostream>
#include <numeric>
#include <random>
namespace arms {
using namespace adjacent;
using V=vector<int>;
using L=long long;
struct Link{int word,next;};
struct Item{int next=-1,l=-1,r=-1,last=-1;};
struct Program {
    vector<Item> v;
    vector<Link> e;
    int mark=-1;
    int create(){int i=v.size();v.emplace_back();return i;}
    void left(int i,int w,bool start){
        auto&q=v[i];int p=e.size();e.push_back({w,q.l});q.l=p;
        if(start)mark=p;
    }
    void right(int i,int w,bool start){
        auto&q=v[i];int p=e.size();e.push_back({w,-1});
        if(q.r==-1)q.r=p;else e[q.last].next=p;
        q.last=p;
        if(start)mark=p;
    }
    void join(int i,int j){assert(v[i].next==-1);v[i].next=j;}
};
struct Track{
    L change=0,vec8=0,mass=0,one=0,wide=0;int len=0;
    uint64_t last=0;
    void cut(){
        if(len){++change;mass+=len;vec8+=(len+7)/8;one+=len==1;if(len>=8)wide+=len;}
        len=0;
    }
    void put(uint64_t x){if(last!=x)cut();last=x;++len;}
};
struct Aud {
    struct Port{
        int l=0,r=0,high=0,phase=-2;
        bool mixed=false,first=false;
        void see(int sign){
            assert(sign>=phase);
            if(sign<0)first=true;
            if(first&&sign>0)mixed=true;
            phase=sign;
        }
    };
    L valley=0,peak=0,rise=0,fall=0,self=0;
    L pending=0,capacity=0,mixed=0,peak_live=0,origin=0;
    L closed=0,late=0,disclosed=0;
    vector<Port> q;
    Track tr[8];
    explicit Aud(int n):q(n){}
    void observe(int a,int b,int x,int y,int in,int out,int c){
        auto&u=q[a];auto&v=q[b];
        assert(u.r==x&&v.l==y);
        bool earlier=u.l>x,done=v.r>y;
        ++u.r;++v.l;
        if(in==out){
            ++self;u.see(0);return;
        }
        if(earlier){--pending;u.see(-1);}
        else ++pending;
        if(done){--pending;v.see(1);}
        else ++pending;
        u.high=std::max(u.high,std::abs(u.l-u.r));
        v.high=std::max(v.high,std::abs(v.l-v.r));
        peak_live=std::max(peak_live,pending);
        int z=2*earlier+done;
        if(z==0)++valley;
        if(z==1)++fall;
        if(z==2)++rise;
        if(z==3)++peak;
        if(earlier)++closed;
        if(done)++closed;
        tr[0].put((uint64_t(a)<<32)|(4*b+z)); // same pair of queues
        tr[1].put(4*a+z); // only the B operand and both signs
        tr[2].put(2*a+earlier);
        tr[3].put(z);
        tr[4].put(earlier);
        tr[5].put(done);
        tr[6].put(c);
        tr[7].put(uint64_t(c)*4+z);
    }
    void finish(){
        for(auto&t:tr)t.cut();
        for(auto v:q){
            assert(v.l==v.r);
            capacity+=v.high;mixed+=v.mixed;
        }
        assert(pending==0&&peak==valley);
    }
};
struct Sweep{
    struct Line{int t,s,n,w,l=0,r=0;};
    vector<Line>b;
    V where,slot;
    int head[256]{};
    int prime=-1;
    explicit Sweep(const Data&d){
        int t=0,last=-1;
        where.resize(d.m,-1);slot.resize(d.m,-1);
        for(auto z:d.bands){
            int a=d.dict.at(z.code).back();
            if(a!=last){assert(a>last);head[a]=b.size();last=a;}
            assert(where.at(z.source)==-1);
            where[z.source]=b.size();b.push_back({t,z.source,z.end-t,z.code});
            t=z.end;
        }
        assert(t==d.m);
    }
    template<class T>void emit(const Data&d,T&pr,Aud&a){
        for(int s=0;s<d.m;){
            int j=where[s];assert(j>=0);
            auto&v=b[j];assert(v.s==s);
            for(int z=0;z<v.n;++z,++s){
                int c=d.letters[s],k=head[c];
                auto&w=b[k];
                int ti=v.t+v.r,to=w.t+w.l;
                if(s==d.mark)prime=to;
                a.observe(j,k,v.r,w.l,ti,to,c);
                bool earlier=v.l>v.r,later=w.r>w.l;
                ++v.r;if(++w.l==w.n)++head[c];
                if(ti==to){
                    int g=pr.create();pr.right(g,w.w,to==prime);pr.join(g,g);
                    continue;
                }
                int g=earlier?slot[ti]:-1,h=later?slot[to]:-1;
                assert((g>=0)==earlier&&(h>=0)==later);
                if(earlier)pr.right(g,v.w,ti==prime);
                if(later)pr.left(h,w.w,to==prime);
                if(earlier&&later)pr.join(g,h);
                else if(earlier)slot[to]=g;
                else if(later)slot[ti]=h;
                else slot[ti]=slot[to]=pr.create();
            }
        }
        assert(prime>=0);
        for(auto&w:b)assert(w.r==w.l&&w.n==w.r);
        a.finish();
    }
};
}
