#pragma once
#include "../suffix/sweep.hpp"
#include "../anonymous/test_tape.hpp"
namespace levels {
using namespace suffix;
constexpr int N=20;
struct Event {int a,w,l,f;};
struct Account {
    int mass[N+1]{},last[N]{};
    int sum(int h)const{
        int v=0;
        for(int i=0;i<=h;i++)v+=mass[i];
        return v;
    }
    int lower(int h,int w){
        int x=sum(h),z=x-last[h];
        mass[h+1]+=w;last[h]=x;
        return z;
    }
    int left(int h)const{return sum(h)-last[h];}
};
struct Program {
    int bits,cut,n=0,m=0,root=-1,operations=0,visits=0,moves=0;
    vector<Event> ops[N];
    Account stream,letter[256];
    vector<int> queue[256];
    Program(int b,int k):bits(b),cut(k){}
    int level(int w)const{return (31-__builtin_clz(unsigned(w)))/bits;}
    void disclose(int a,int w){
        if(!w)return;
        int h=level(w);
        int u=stream.lower(h,w),v=letter[a].lower(h,w);
        ops[h].push_back({a,w,u,v});
        visits+=2*(h+1);++operations;n+=w;
    }
    void external(int a,int w,int p){
        if(n<=p&&p<n+w)root=m+p-n;
        for(int j=0;j<w;j++)queue[a].push_back(m++);
        stream.mass[0]+=w;letter[a].mass[0]+=w;n+=w;
    }
    void put(int a,int w,int p){
        if(w<=cut)external(a,w,p);
        else if(p>=n&&p<n+w){
            int x=n+w;
            disclose(a,p-n);external(a,1,p);disclose(a,x-n);
        }else disclose(a,w);
    }
    // Direct run transducer. Initial alphabet is the one from the
    // bitstream. No input histogram or stable destination is supplied.
    void compile(const Tape& t){
        auto q=t.alphabet;int zeros=0,phase=1,prev=0;
        auto flush=[&](){
            if(zeros+prev)put(q[0],zeros+prev,t.p);
            zeros=0;phase=1;
        };
        for(int x:t.a){
            if(x<2){zeros+=phase*(x+1);phase*=2;continue;}
            flush();
            if(x==int(q.size())+1)break;
            int k=x-1,c=q[k];moves+=k;
            std::memmove(q.data()+1,q.data(),k);q[0]=c;
            prev=1;
        }
        assert(n>0&&root>=0&&m==stream.mass[0]);
    }
};
}
