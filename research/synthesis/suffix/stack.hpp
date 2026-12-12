#pragma once
#include "sweep.hpp"
namespace namestack {
using namespace suffix;
// Distinct abstract key at each interface. For the initial BWT order
// the key entering i equals LF(i), the key leaving it equals i.
// No pointer to a predecessor record or to a future row is maintained.
struct Record {
    int depth=0,t=-1,len=0,mark=-1;
    uint64_t hash=0;
};
struct Arrow {
    int row,enter,leave,len,mark;
    uint64_t hash;
};
constexpr uint64_t prime=0x7311021b17f870afULL;
struct Stats {
    int app=0,joins=0,skip=0,higher=0,peak=0,live=0,pure=0,maxd=0,root=0,rootmark=0,maxloop=0,opened=0;
    long long depthsum=0,skips=0;
};
struct Collect {
    vector<Record> regs;
    vector<Arrow> out;
    vector<uint64_t> powers;
    Stats b;
    int height;
    explicit Collect(int n,int h):regs(n),powers(n+1,1),height(h){
        for(int i=1;i<=n;i++)powers[i]=powers[i-1]*prime;
    }
    void step(int row,int x,int t,int a,bool primary){
        int d=regs[x].depth;
        assert(d<=height&&regs[x].t<0);
        b.maxd=std::max(b.maxd,d);b.depthsum+=d;
        Record r{d,t,1,primary?0:-1,uint64_t(1+a)};
        int pops=0;
        for(;;){
            if(r.t==x){++b.root;break;}
            Record& q=regs[r.t];
            if(q.t<0){
                assert(q.depth<=d+1);
                q.depth=std::min(d+1,height);
                break;
            }
            if(q.depth>d){++b.higher;break;}
            ++pops;++b.joins;
            if(q.mark>=0){assert(r.mark<0);r.mark=r.len+q.mark;}
            r.hash=r.hash*powers[q.len]+q.hash;
            r.len+=q.len;r.t=q.t;q={};--b.live;
        }
        b.maxloop=std::max(b.maxloop,pops);
        ++b.app;
        if(d==height||r.t==x){
            out.push_back({row,x,r.t,r.len,r.mark,r.hash});
            regs[x]={};
        }else{
            regs[x]=r;++b.live;b.peak=std::max(b.live,b.peak);
        }
    }
    void run(const ColumnWord& u){
        vector<int> f(u.value.size()+1);
        std::partial_sum(u.size.begin(),u.size.end(),f.begin()+1);
        auto cuts=f;int a=0,i=0;
        for(auto z:u.runs)for(int j=0;j<z.w;j++){
            while(i>=cuts[a+1])++a;
            step(i,f[z.a]++,i,a,i==u.p);++i;
        }
        assert(!b.live);
    }
    // Auditor uses full successor ranks. Its round is synchronous.
    // A point cycle survives indefinitely.
    void check(const ColumnWord& u)const{
        auto x=u.psi(),f=u.labels();
        vector<int> active(u.n);std::iota(active.begin(),active.end(),0);
        for(int j=0;j<height;j++){
            vector<int> next;
            for(int i:active)if(i<=x[i])next.push_back(x[i]);
            if(next.size()==active.size())break;
            vector<int> q;
            for(int i:next){int y=i;while(x[y]<y)y=x[y];q.push_back(x[y]);}
            for(int z=0;z<int(next.size());z++)x[next[z]]=q[z];
            active=std::move(next);
        }
        auto raw=u.psi();
        vector<int> id(u.n,-1);
        for(int i=0;i<int(out.size());i++)id[out[i].enter]=i;
        assert(active.size()==out.size());
        int total=0;
        for(int i:active){
            auto it=std::lower_bound(out.begin(),out.end(),i,[](auto y,int h){return y.row<h;});
            assert(it!=out.end()&&it->row==i);
            auto e=*it;
            assert(id[e.leave]>=0&&out[id[e.leave]].row==x[i]);
            int s=i,m=-1;uint64_t h=0;
            for(int j=0;j<e.len;j++){
                if(s==u.p)m=j;
                h=h*prime+1+f[s];s=raw[s];++total;
            }
            assert(s==x[i]&&m==e.mark&&h==e.hash);
        }
        assert(total==u.n);
    }
};
}
