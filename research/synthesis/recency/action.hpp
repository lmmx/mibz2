#pragma once
#include "local.hpp"
#include <array>
namespace session {
using namespace recency;
using U=uint64_t;
inline int bits(U m){return __builtin_popcountll(m);}
inline U bit(int i){assert(0<=i&&i<64);return U(1)<<i;}
inline int first(U m){assert(m);return __builtin_ctzll(m);}
struct Moves{long long hits=0,probes=0,miss=0,shifts=0,steps=0,cold=0,evict=0,newnames=0,uses=0,stores=0,holes=0,flush=0;};
// A word has a list of distinct input slots, an ordered list of these
// slots on exit, and one payload per touched slot. No byte name enters.
struct Strip {int origin,w,k;};
struct Payload {
    int r=0,n=0;
    vector<int> thin;
    vector<Strip> rods;
    bool operator==(const Payload&v)const{
        if(r!=v.r||n!=v.n||thin!=v.thin||rods.size()!=v.rods.size())return false;
        for(int i=0;i<int(rods.size());i++){
            auto l=rods[i],h=v.rods[i];
            if(l.origin!=h.origin||l.w!=h.w||l.k!=h.k)return false;
        }
        return true;
    }
    void add(const Payload&v,int l,int m) {
        for(auto k:v.thin)thin.push_back(m+k);
        for(auto s:v.rods)rods.push_back({l+s.origin,s.w,n+s.k});
        n+=v.n;
    }
};
struct Action {
    int n=0,m=0,mark=-1;
    vector<int> recent; // recency order, indices into port
    vector<Payload> port;
    int size()const{return port.size();}
    // Input ordinal of slot r AFTER this action, given the order of
    // untouched inputs. d is small but the actual alphabet may be 256.
    int origin(int r)const{
        if(r<size())return port[recent[r]].r;
        int k=r-size();
        for(int i=0;i<=r;i++){
            bool touched=false;
            for(auto& u:port)if(u.r==i){touched=true;break;}
            if(!touched&&!k--)return i;
        }
        std::abort();
    }
    int push(int r){
        int j;
        if(r<size()){
            j=recent[r];
            std::rotate(recent.begin(),recent.begin()+r,recent.begin()+r+1);
        }else{
            j=size();
            int v=origin(r);
            port.emplace_back();port.back().r=v;recent.insert(recent.begin(),j);
        }
        return j;
    }
    void event(int r,int w,int primary) {
        auto& z=port[push(r)];
        auto take=[&](int l,int h){
            if(h)z.rods.push_back({n+l,h,z.n+l});
        };
        if(w<=16){
            if(n<=primary&&primary<n+w)mark=m+primary-n;
            for(int i=0;i<w;i++)z.thin.push_back(m++);
        }else if(n<=primary&&primary<n+w){
            int q=primary-n;take(0,q);mark=m;z.thin.push_back(m++);take(q+1,w-q-1);
        }else take(0,w);
        z.n+=w;n+=w;
    }
    Action join(const Action& v)const{
        Action z=*this;
        assert(z.mark<0||v.mark<0);
        if(v.mark>=0)z.mark=m+v.mark;
        z.m+=v.m;z.n+=v.n;
        vector<int> at(v.size());
        vector<bool> touched(size());
        for(int j=0;j<v.size();j++){
            auto& p=v.port[j];int k;
            if(p.r<size()){
                k=recent[p.r];touched[k]=true;
            }else{
                k=z.size();z.port.emplace_back();z.port.back().r=origin(p.r);
            }
            z.port[k].add(p,n,m);at[j]=k;
        }
        z.recent.clear();
        for(int j:v.recent)z.recent.push_back(at[j]);
        for(int j:recent)if(!touched[j])z.recent.push_back(j);
        return z;
    }
    bool operator==(const Action&v)const{
        return n==v.n&&m==v.m&&mark==v.mark&&port==v.port&&recent==v.recent;
    }
};
// State holds count, tag and a page cursor in one register. Packed epochs
// avoid splitting a position interval at 2^15. At most 16 new positions
// are written per store. A page is closed at or beyond position 240.
struct Page {std::array<uint16_t,256> loc;int next,len,base;};
struct Ledger {
    std::array<int,256> heads;
    vector<Page> pages;
    Atlas g;int root=-1,n=0,m=0;
    Cuts counts{},at{};
    Moves b;
    Ledger(){heads.fill(-1);}
    static int color(U s){return (s>>20)&255;}
    void close(int a,uint32_t code,int next){
        assert(code);
        Page& z=pages[(code>>8)&65535];
        z.next=next;z.len=code&255;at[a+1]+=z.len;
        ++b.flush;
    }
    // The chart is local to a slot, without a resolution pass over its
    // literal tokens. The outer register knows only the next free position.
    U apply(U s,const Payload& p,int i){
        ++b.uses;
        int a=color(s),k=s&0xfffff;
        uint32_t pos=s>>32;
        for(auto r:p.rods)g.thick.push_back({n+r.origin,k+r.k,r.w,a});
        int z=p.thin.size();if(z)++b.holes;
        for(int j=0;j<z;){
            int y=m+p.thin[j];
            uint32_t epoch=(1+(y>>15))<<24;
            if(((pos^epoch)&0xff0000ff)>239){
                int q=pages.size();assert(q<65536);
                if(pos)close(a,pos,q);else heads[a]=q;
                pages.emplace_back();
                pages.back().base=y&~32767;
                pos=epoch|(q<<8);
            }
            auto& page=pages[(pos>>8)&65535];
            // All thin offsets of a packet fit in 512. A slot can span
            // two epochs in principle. Shift only the packet's first site.
            int w=std::min(16,z-j);
            for(int h=0;h<w;h++){
                int t=m+p.thin[j+h]-page.base;
                assert(0<=t&&t<=65535);
                page.loc[(pos&255)+h]=t;
            }
            ++b.stores;j+=w;pos+=w;
        }
        (void)i;
        assert(k+p.n<=900000);
        return U(k+p.n)|(U(a)<<20)|(U(pos)<<32);
    }
    void finish(U s){
        int a=color(s);assert(!counts[a]);
        counts[a]=s&0xfffff;
        if(s>>32)close(a,s>>32,-1);
    }
    void seal(){
        int sum=0;
        for(int i=0;i<256;i++){
            int x=counts[i];counts[i]=sum;sum+=x;
            at[i+1]+=at[i];
        }
        counts[256]=sum;
        assert(sum==n&&at[256]==m&&root>=0);
        // A packet writes in order of its incoming names. Restore only
        // the heavy strips to L order. The diagnostic charges this sort.
        std::sort(g.thick.begin(),g.thick.end(),[](auto a,auto b){return a.l<b.l;});
        Cuts start{};
        for(auto& w:g.thick){w.f+=counts[w.a];++start[w.a+1];}
        std::partial_sum(start.begin(),start.end(),start.begin());
        g.order.resize(g.thick.size());
        for(int i=0;i<int(g.thick.size());i++)g.order[start[g.thick[i].a]++]=i;
        g.n=n;g.ports=m;
        for(int d:{0,1}){
            int x=0;
            for(int j=0;j<int(g.thick.size());j++){
                auto t=g.thick[d?g.order[j]:j];int y=d?t.f:t.l;
                if(x<y)g.gap[d].push_back({x,y-x});
                assert(x<=y);x=y+t.w;
            }
            if(x<n)g.gap[d].push_back({x,n-x});
        }
    }
    void audit(const Layout& v)const{
        assert(v.n==n&&v.m==m&&v.root==root&&v.counts==counts&&v.at==at);
        assert(v.g.thick.size()==g.thick.size()&&v.g.order==g.order);
        for(int i=0;i<int(g.thick.size());i++){
            auto x=g.thick[i],y=v.g.thick[i];
            assert(x.l==y.l&&x.f==y.f&&x.a==y.a&&x.w==y.w);
        }
        for(int i=0;i<256;i++){
            int j=0,k=0;
            for(int q=heads[i];q>=0;q=pages[q].next){
                const Page& z=pages[q];
                for(int h=0;h<z.len;h++){
                    auto& f=v.queue[i].at(j);
                    assert(z.loc[h]+z.base==f.base+f.q.at(k));
                    if(++k==int(f.q.size())){k=0;++j;}
                }
            }
            assert(!k&&j==int(v.queue[i].size()));
        }
    }
};
// Low bit is the most recent handle. Cold handles are oldest first.
// Only the current registers, the cursor and survivor mask cross a call.
struct Machine {
    Ledger& l;
    int sigma,count;
    U live;
    std::array<U,64> box{};
    vector<U> cold;
    explicit Machine(const Bytes& a,Ledger& l):l(l),sigma(a.size()),count(std::min(64,sigma)),live(low(count)){
        for(int i=sigma;i-->count;)cold.push_back(U(a[i])<<20);
        for(int i=0;i<count;i++)box[count-1-i]=U(a[i])<<20;
    }
    U get(int j)const{return box[(count-1-j)&63];}
    void apply(const Action&v){
        int d=v.size();assert(d<=32);
        U selected=0;
        int ids[256],list[32];
        std::array<U,32> post{};
        for(int i=0;i<d;i++){
            int r=v.port[i].r;
            if(r<64)selected|=bit(r);
            ids[r]=i;list[i]=r;
        }
        std::sort(list,list+d);
        U active=_pdep_u64(selected,live);
        int pop=bits(active);
        live^=active;
        for(int j=0;j<d;j++){
            int r=list[j],i=ids[r];
            U h;
            if(j<pop){
                ++l.b.hits;
                h=get(first(active));active&=active-1;
            }else{
                ++l.b.cold;int k=sigma-1-r;
                h=cold.at(k);
                l.b.shifts+=int(cold.size())-1-k;
                cold.erase(cold.begin()+k);
            }
            post[i]=l.apply(h,v.port[i],i);
        }
        for(U a=live>>(64-d);a;){
            int j=63-__builtin_clzll(a);a^=bit(j);
            cold.push_back(get(64-d+j));++l.b.evict;
        }
        for(int j=d-1;j>=0;j--)box[(count++)&63]=post[v.recent[j]];
        live=(live<<d)|low(d);
        assert(bits(live)+int(cold.size())==sigma);
        if(v.mark>=0)l.root=l.m+v.mark;
        l.m+=v.m;l.n+=v.n;
    }
    void finish(){
        for(auto x:cold)l.finish(x);
        for(U a=live;a;a&=a-1)l.finish(get(first(a)));
        l.seal();
    }
};
inline Ledger generate(const Tape&t,const Raw& a,int size){
    Ledger l;Machine u(t.alphabet,l);
    for(int i=0;i<int(a.rank.size());){
        Action v;
        for(int j=0;j<size&&i<int(a.rank.size());j++,i++)
            v.event(a.rank[i],a.width[i],t.p-l.n);
        ++l.b.steps;u.apply(v);
    }
    u.finish();return l;
}
}
