// Operations consume one already paid range but need not spell it.
// Every new byte in the test depends on its own salt, ordinal and a source byte.
#include "policy.hpp"
#include <random>
using namespace launch;
namespace{
struct Task{int d,n,s,k,t=0,worker=-1;};
using Data=vector<uint64_t>;
void act(Data&z,const Task&q){
    for(int i=0;i<q.n;i++)z[q.d+i]=(z[q.s+i%q.k]*0xc2b2ae3d27d4eb4fULL)^uint64_t(q.d+i+1);
}
void check(int n,int b,vector<Task>&v,std::mt19937&r){
    Data z(n);for(auto&x:z)x=r();
    Data ref=z;
    V write(n),held((n+b+63)/64,-1),prev(n+1,-1),lane(n+1);
    vector<Clock::Mask> flag(held.size());
    int high=0;
    for(auto&q:v){
        int ready=1;
        for(int j=q.s;j<q.s+q.k;j++)ready=max(ready,write[j]+1);
        int a=(q.d+b)/64,h=(q.d+q.n-1+b)/64,l=(q.s+b)/64,w=(q.s+q.k-1+b)/64;
        auto f=(l>h?flag[l]:0)|(w>h?flag[w]:0);
        q.t=Clock::next(ready,f);assert(q.t<=n);
        high=max(high,q.t);
        if(prev[q.t]!=h)lane[q.t]=int(r()%8);
        q.worker=lane[q.t];prev[q.t]=a;
        flag[a]|=Clock::flag(q.t);flag[h]|=Clock::flag(q.t);
        for(int x=q.d;x<q.d+q.n;x++){assert(!write[x]);write[x]=q.t;}
        act(ref,q);
    }
    for(int t=1;t<=high;t++){
        std::fill(held.begin(),held.end(),-1);
        for(auto&q:v)if(q.t==t){
            for(int j=q.d;j<q.d+q.n;j++){
                int&h=held[(j+b)/64];assert(h<0||h==q.worker);h=q.worker;
            }
        }
        for(auto k=v.size();k-->0;)if(v[k].t==t){
            auto&q=v[k];
            for(int j=q.s;j<q.s+q.k;j++){
                int h=held[(j+b)/64];assert(h<0||h==q.worker);
            }
            act(z,q);
        }
    }
    assert(ref==z);
}
}
int main(){
    std::mt19937 r(1131226);
    int count=0,parts=0;
    for(int i=0;i<16384;i++){
        int n=100+r()%4096;
        vector<Task>q;
        for(int x=n-1-int(r()%32);x>9;){
            int k=1+int(r()%min(n-x,128));int s=x+r()%(n-x-k+1);
            int w=min(x,9+int(r()%64));q.push_back({x-w,w,s,k});
            x-=w+int(r()%34);
        }
        check(n,i%64,q,r);count++;parts+=q.size();
    }
    // Serial dependencies force a wrap of the tracked residues.
    for(int b=0;b<64;b++){
        vector<Task>q;
        for(int i=128;i-->0;)q.push_back({i*9,9,i*9+9,11});
        check(128*9+11,b,q,r);count++;parts+=q.size();
    }
    std::cout<<count<<" experiments, "<<parts<<" varying ranges, all offsets, unique destination tags\n";
}
