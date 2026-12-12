#pragma once
#include "input.hpp"
namespace address {
struct Copy { int dst,src,n; };
struct Call { int dst=0,n=0,steps=0; };
struct Edge { int x,id; };
struct Tally {
    int visits=0,needed=0,seen=0,zero=0,reads=0,pieces=0;
    int cycles=0,longest=0,ring=0,split=0,writes=0,singles=0,filled=0;
    int counts[3]={},bytes[3]={},n16[3]={},n64[3]={};
    long long requested=0,volume=0;
};
template<bool audit=false,bool stats=true>
struct Writer {
    const Input& p;
    const Book& g;
    Tally b;
    vector<int> addr,in,q;
    vector<Call> request;
    vector<Edge> step;
    vector<Copy> pending;
    vector<Byte> out,flags;
    int first;
    explicit Writer(const Input& a):p(a),g(p.book),first(p.first()){}
    void flag(int x,int n){
        if constexpr(audit){
            assert(0<=x&&x+n<=p.final);
            for(int j=x;j<x+n;j++){assert(!flags[j]);flags[j]=1;}
        }
    }
    void copy(int dst,int src,int n,int reason){
        if(!n)return;
        assert(n>0&&abs(dst-src)>=n);
        pending.push_back({dst,src,n});
        if constexpr(stats){
            ++b.counts[reason];b.bytes[reason]+=n;
            b.n16[reason]+=n<=16;b.n64[reason]+=n>=64;
        }
    }
    int len(int id)const{return output_length(g.length(id));}
    void send(int id,int dst){
        assert(id>0);
        if(id<first){
            auto a=p.symbol(id);flag(dst,a.len);
            if(a.len)memset(out.data()+dst,a.value,a.len);
            if constexpr(stats){
                ++b.singles;b.filled+=a.len;
            }
        }else if(addr[id]<0){
            addr[id]=dst;if constexpr(stats)++b.needed;
        }else copy(dst,addr[id],len(id),0);
    }
    template<bool reverse>
    static int where(Call v,int t,int k){
        assert(t>=0&&k>=0&&t+k<=v.n);
        return v.dst+(reverse?v.n-t-k:t);
    }
    template<bool reverse>
    void merge(Call& a,Call v){
        if(!v.n)return;
        if(!a.n){a=v;return;}
        if(a.steps<v.steps)swap(a,v);
        assert(v.n<=a.n);
        copy(v.dst,where<reverse>(a,0,v.n),v.n,1);
    }
    template<bool reverse>
    int follow(int i)const{return reverse?g.a[i].next:g.a[i].prev;}
    template<bool reverse>
    void private_state(int i,Call& v){
        if(!v.n)return;
        assert(v.steps>0);
        if constexpr(stats)++b.seen;
        int id=g.a[i].word,w=len(id);
        assert(id>0&&w<=v.n);
        if(w)send(id,where<reverse>(v,0,w));
        v.n-=w;--v.steps;
        if constexpr(!reverse)v.dst+=w;
        assert(v.steps||!v.n);
    }
    template<bool reverse>
    void forward(int i,int base){
        auto v=request[i-base];private_state<reverse>(i,v);
        if(v.n){
            int j=follow<reverse>(i);assert(j>=base);
            merge<reverse>(request[j-base],v);
        }
    }
    // All incoming trees have been discharged. Demands are known
    // at every site of the cycle before picking the physical seed.
    template<bool reverse>
    void loop(int i,int base){
        vector<int> c,off;
        int a=0,r=i,h=0;
        do{
            in[r-base]=0;
            if(request[r-base].steps>request[i-base].steps){
                a=c.size();i=r;
            }
            c.push_back(r);off.push_back(h);h+=len(g.a[r].word);
            r=follow<reverse>(r);
        }while(r!=c[0]);
        int k=c.size();auto seed=request[i-base];
        if constexpr(stats)++b.cycles;
        if(!seed.n)return;
        if(seed.steps>=k){
            assert(h>0&&seed.n>=h);
            if constexpr(stats){++b.ring;b.longest=max(b.longest,seed.steps/k);}
            // Longer than one period. Each short cyclic shift can
            // be taken from the longest by at most two intervals.
            for(int j=0;j<k;j++)if(j!=a&&request[c[j]-base].n){
                auto y=request[c[j]-base];
                int t=off[j]-off[a]+(j<a?h:0);
                int w=(t+y.n<=seed.n)?y.n:h-t;
                assert(0<=w&&w<=y.n&&y.n-w<=seed.n);
                copy(where<reverse>(y,0,w),where<reverse>(seed,t,w),w,2);
                copy(where<reverse>(y,w,y.n-w),where<reverse>(seed,0,y.n-w),y.n-w,2);
            }
            int index=pending.size();
            for(int t=h;t<seed.n;){
                int n=min(t,seed.n-t);
                copy(where<reverse>(seed,t,n),where<reverse>(seed,0,n),n,2);
                t+=n;
            }
            std::reverse(pending.begin()+index,pending.end());
            int s=i;
            for(int j=0;j<k;j++){
                private_state<reverse>(s,seed);s=follow<reverse>(s);
            }
            assert(seed.n==request[i-base].n-h);
        }else{
            // Open the cycle into a line. Split each request at
            // most once. All wrapped parts use the first state.
            for(int j=1;j<k;j++){
                auto& y=request[c[j]-base];
                if(!y.n||y.steps<=k-j)continue;
                int w=h-off[j];assert(w<=y.n);
                if constexpr(stats)++b.split;
                Call t={where<reverse>(y,w,y.n-w),y.n-w,y.steps-k+j};
                y={where<reverse>(y,0,w),w,k-j};
                merge<reverse>(request[c[0]-base],t);
            }
            for(int j:c)forward<reverse>(j,base);
        }
    }
    // Down follows LF and is written right to left, with every
    // child itself in output order. Up is written left to right.
    template<bool reverse>
    void phase(const Stage& s){
        int a=s.wires,n=s.n;
        request.assign(n,Call{});
        in.assign(n,0);q.clear();
        for(int k=s.first;k<s.last;k++)if(addr[k]>=0){
            auto z=g.r[k];auto path=reverse?z.down:z.up;
            int size=output_length(path.len);
            if(!size)continue;
            int dst=addr[k]+(reverse?output_length(z.up.len):0);
            if constexpr(stats){b.requested+=path.count;b.volume+=size;++b.pieces;}
            merge<reverse>(request[path.start-a],{dst,size,path.count});
        }
        for(int i=a;i<a+n;i++){
            int j=follow<reverse>(i);
            if(j>=0)++in[j-a];
        }
        for(int i=0;i<n;i++)if(!in[i])q.push_back(a+i);
        for(int k=0;k<int(q.size());k++){
            int i=q[k],j=follow<reverse>(i);
            forward<reverse>(i,a);
            if(j>=0&&!--in[j-a])q.push_back(j);
        }
        for(int i=0;i<n;i++)if(in[i])loop<reverse>(a+i,a);
    }
    bool root(){
        int m=p.terminal.size();
        step.resize(m);
        for(auto z:p.reports)for(int i=0;i<z.w;i++)step[z.y+i]={z.x+i,z.label};
        int j=p.mark,k=p.final,raw=p.raw,visits=0;
        // A short orbit cannot reach the end of the raw clock.
        do{
            int y=p.terminal[j];auto t=step[y];
            if(!t.id)return false;
            auto l=g.length(t.id);
            k-=output_length(l);raw-=input_length(l);
            if(k<0||raw<0||++visits>m)return false;
            if(output_length(l))send(t.id,k);
            else if constexpr(stats)++b.zero;
            j=t.x;
        }while(j!=p.mark);
        if constexpr(stats)b.visits=visits;
        return !k&&!raw&&visits==m;
    }
    void levels(){
        for(int i=int(g.stages.size());i--;){
            auto s=g.stages[i];
            phase<true>(s);phase<false>(s);
        }
    }
    void copy_out(){
        for(int j=int(pending.size());j--;){
            auto v=pending[j];
            if constexpr(audit){
                for(int k=0;k<v.n;k++)assert(flags[v.src+k]);
                flag(v.dst,v.n);
            }
            memcpy(out.data()+v.dst,out.data()+v.src,v.n);
        }
        if constexpr(audit)for(Byte x:flags)assert(x==1);
    }
    bool run(){
        if(p.unfinished)return false;
        if constexpr(audit)flags.assign(p.final,0);
        if constexpr(stats)b=Tally{};
        out.resize(p.final);pending.clear();
        addr.assign(g.r.size(),-1);
        if(!root())return false;
        levels();
        copy_out();
        if constexpr(stats)assert(b.filled+b.bytes[0]+b.bytes[1]+b.bytes[2]==p.final);
        return true;
    }
};
}
