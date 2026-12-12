#pragma once
#include "../groups/forecast.hpp"
#include "../chords/path.hpp"
#include <immintrin.h>
namespace masks {
using namespace chords;
using U=uint64_t;
inline U low(int k){return k==64?~U(0):(U(1)<<k)-1;}
inline int pop(U a){return __builtin_popcountll(a);}
inline int words(int n){return (n+63)/64;}
struct Bits: vector<U> {
    int n=0;
    int extend(int k){
        int i=n;n+=k;resize(words(n)+1);return i;
    }
    void block(int k){
        n=0;clear();extend(k);
    }
    U load(int i,int k=64) const{
        assert(k>=0&&k<=64&&i>=0);
        int a=i>>6,b=i&63;
        U x=(*this)[a]>>b;
        if(b+k>64)x|=(*this)[a+1]<<(64-b);
        return x&low(k);
    }
    void add(int i,U value,int k){
        assert(i>=0&&i+k<=n&&k>=0&&k<=64&&!(value&~low(k)));
        int a=i>>6,b=i&63;
        (*this)[a]|=value<<b;
        if(b+k>64)(*this)[a+1]|=value>>(64-b);
    }
    void ones(int i,int k){
        while(k>=64){add(i,~U(0),64);i+=64;k-=64;}
        if(k)add(i,low(k),k);
    }
    void take(int i,const Bits& x,int j,int k){
        for(int a=0;a<k;a+=64){
            int b=std::min(k-a,64);add(i+a,x.load(j+a,b),b);
        }
    }
    int count(int i,int k) const{
        int total=0;
        for(int a=0;a<k;a+=64)total+=pop(load(i+a,std::min(k-a,64)));
        return total;
    }
    bool get(int i)const{return ((*this)[i>>6]>>(i&63))&1;}
};
struct Graph: Net {
    Bits ports[2];
    vector<int> base;
    int slots()const{return ports[0].n;}
    int state(int k){
        int i=vertex();v[i].w=k;base.push_back(slots());
        for(auto& side:ports)side.extend(k);
        return i;
    }
    int edge(int i,int j,int k,int label){
        int z=add(i,j,k,label);v[j].w-=k;return z;
    }
    void from(const groups::Contacts& c){
        for(auto& x:c.p.g)state(x.w);
        for(auto a:c.e){
            int t=edge(a.u,a.v,a.k,c.p.g[a.u].a+1);
            for(int h=a.first;h<a.last;h++){
                auto b=c.z[h];ports[OUT].ones(base[a.u]+b.x,b.k);
            }
            ports[IN].ones(base[a.v]+a.y,a.k);
            join(t,OUT);join(t,IN);
        }
        assert(slots()==c.p.mass&&n==c.s.hits);
    }
    bool sane()const{
        for(int s:{OUT,IN}){
            int k=0;vector<char> used(size());
            for(int i=0;i<order();i++){
                int z=0;
                each(i,s,[&](int a){assert(e[a].at[s]==i&&!used[a]++);z+=e[a].w;});
                if(ports[s].count(base[i],v[i].w)!=z)return false;
                k+=z;
            }
            if(k!=n)return false;
        }
        return Split().arrange(*this,false);
    }
};
struct Charge {
    int core=0,rawwords=0,arcwords=0;
    int total=0,removed=0,chords=0,cc=0,ct=0,tc=0,tt=0;
    int deaths=0,births=0,live=0,mix=0;
    long long mass[2][2]={};
};
// flags[OUT] is the image of the forward prediction at every edge
// (including at each chord just before taking that chord).
// flags[IN] is the preimage in the reverse direction after taking it.
struct Core {
    const Graph& g;
    Choice p;
    Charge b;
    vector<int> starts,topo,middle;
    Bits flags[2];
    Graph out;
    explicit Core(const Graph& x):g(x),p(x){}
    void choose(){
        p.greedy(false);
        vector<int> d(g.order());
        for(int j=0;j<g.size();j++){
            starts.push_back(b.total);
            auto a=g.e[j];b.total+=a.w;b.arcwords+=words(a.w);
            if(p.state[j]==TREE){++d[a.at[IN]];b.removed+=a.w;}
            else ++b.chords;
        }
        for(int i=0;i<g.order();i++){
            if(!d[i])topo.push_back(i);
            b.rawwords+=words(g.v[i].w);
        }
        for(int t=0;t<g.order();t++){
            assert(t<int(topo.size()));
            g.each(topo[t],OUT,[&](int j){
                if(p.state[j]==TREE&&!--d[g.e[j].at[IN]])topo.push_back(g.e[j].at[IN]);
            });
        }
        assert(b.total==g.n);
    }
    void direction(int way){
        int rev=1-way;
        auto& a=flags[way];
        a.block(g.n);
        Bits incoming,leaving;
        for(int t=0;t<g.order();t++){
            int i=topo[way?g.order()-1-t:t];
            int start=g.base[i],width=g.v[i].w;
            incoming.block(width);leaving.block(width);
            int r=0;
            g.each(i,rev,[&](int j){
                int k=g.e[j].w;
                if(p.state[j]==TREE)incoming.take(r,a,starts[j],k);
                else incoming.ones(r,k);
                r+=k;
            });
            int h=0,l=0;
            for(int u=0;u<width;u+=64){
                int k=std::min(width-u,64);
                U x=g.ports[rev].load(start+u,k),y=g.ports[way].load(start+u,k);
                int nx=pop(x),ny=pop(y);
                U m=_pdep_u64(incoming.load(h,nx),x);
                leaving.add(l,_pext_u64(m,y),ny);
                h+=nx;l+=ny;
                b.mix+=x!=y;
            }
            assert(h==r);r=0;
            g.each(i,way,[&](int j){
                int k=g.e[j].w;
                a.take(starts[j],leaving,r,k);
                r+=k;
            });
            assert(l==r);
        }
    }
    void count(){
        middle.resize(g.size());
        for(int j=0;j<g.size();j++){
            auto a=g.e[j];int z=starts[j];
            if(p.state[j]!=TREE){
                int u=out.state(a.w);
                int x=flags[OUT].count(z,a.w),y=flags[IN].count(z,a.w);
                b.cc+=x;b.tc+=a.w-x;b.ct+=a.w-y;
                b.births+=x>0;b.deaths+=y>0;
                for(int s:{OUT,IN})out.ports[s].take(out.base[u],flags[1-s],z,a.w);
            }else{
                int n=0;
                for(int k=0;k<a.w;k+=64){
                    int w=std::min(a.w-k,64);
                    U x=flags[OUT].load(z+k,w),y=flags[IN].load(z+k,w);
                    n+=pop(x&y);
                    b.mass[1][1]+=pop(x&y);
                    b.mass[1][0]+=pop(x&~y);
                    b.mass[0][1]+=pop(~x&y);
                    b.mass[0][0]+=w-pop(x|y);
                }
                middle[j]=n;b.live+=n>0;b.core+=n;
            }
        }
        assert(b.tc==b.ct&&b.cc==out.slots()-b.ct);
        b.tt=g.slots()-g.n-b.tc;
        assert(b.tt>=0&&out.slots()==g.n-b.removed);
    }
    void reach(){
        choose();direction(OUT);direction(IN);count();
    }
};
}
