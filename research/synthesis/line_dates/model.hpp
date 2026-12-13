#pragma once
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <numeric>
#include <vector>
namespace launch{
using std::min;using std::max;using std::vector;
using V=vector<int>;
using Word=uint64_t;
struct Copy{int d,s,n,w,t;int l=0,r=0,caller=1;};
struct Jobs{
    int id,size,arcs=0;
    vector<Copy> q;
    explicit Jobs(std::istream&f){
        int n;f>>id>>size>>n;assert(f);
        q.resize(n);V end(n);
        for(int i=0;i<n;i++){
            auto&c=q[i];
            f>>c.d>>c.s>>c.n>>c.w>>c.t;
            assert(f&&0<=c.d&&c.d+c.n<=c.s&&c.s+c.n<=size&&(!i||c.d+c.n<=q[i-1].d));
            // Negative destination starts are increasing.
            end[i]=-c.d;
            c.l=std::upper_bound(end.begin(),end.begin()+i,-(c.s+c.n))-end.begin();
            c.r=std::upper_bound(end.begin(),end.begin()+i,-c.s)-end.begin();
            int h=0;
            for(int j=c.l;j<c.r;j++){
                assert(q[j].w>c.w&&q[j].d>=c.s&&q[j].d+q[j].n<=c.s+c.n);
                q[j].caller=max(q[j].caller,c.w);h=max(h,q[j].t);arcs++;
            }
            assert(c.t==1+h);
        }
    }
    V latest(int high)const{
        V limit(q.size(),high);
        for(int i=int(q.size());i-->0;){
            auto&c=q[i];
            assert(limit[i]>=c.t);
            for(int j=c.l;j<c.r;j++)limit[j]=min(limit[j],limit[i]-1);
        }
        return limit;
    }
};
struct Assign{
    int top=0,moved=0,skips=0,bad=0;
    V time;
    void issue(const Jobs& a,int bias,int mode,int cap=11){
        vector<Word> w((a.size+bias+63)/64);
        V limit;
        if(mode==2)limit=a.latest(cap);
        time.resize(a.q.size());
        for(int i=0;i<int(a.q.size());i++){
            auto c=a.q[i];int t=1;
            for(int j=c.l;j<c.r;j++)t=max(t,1+time[j]);
            int x=(c.d+bias)/64,y=(c.d+c.n-1+bias)/64,l=(c.s+bias)/64,r=(c.s+c.n-1+bias)/64;
            Word forbid=(l>y?w[l]:0)|(r>y?w[r]:0);
            int h=mode==2?limit[i]:(mode==0?t:63);
            assert(t<=h&&h<64);
            while(t<h&&((forbid>>t)&1)){t++;skips++;}
            bad+=(forbid>>t)&1;
            w[x]|=Word(1)<<t;w[y]|=Word(1)<<t;
            time[i]=t;top=max(top,t);moved+=t!=c.t;
        }
    }
};
}
