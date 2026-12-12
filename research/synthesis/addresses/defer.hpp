#pragma once
#include "../diagonal/test.hpp"
#include <map>
namespace deferred{
using namespace diag;
using std::max;using std::min;
struct Strip{int f,l,w,symbol,first=0,sub=0,h=0;};
struct Index{
    vector<Strip> v;
    int start,n,p;
    Index(const Column&c,char mode):n(c.n),p(c.primary){
        // Recover the stable order of WHOLE strips. No row index.
        int head[257]={};
        for(auto&u:c.runs)head[u.symbol+1]++;
        std::partial_sum(head,head+257,head);
        v.resize(c.runs.size());
        vector<int> order(v.size());
        int z=0;
        for(auto&u:c.runs){
            int i=head[u.symbol]++;
            v[i]={0,u.source,u.len,u.symbol};order[z++]=i;
        }
        int t=0;
        start=-1;
        for(int i=0;i<z;i++){
            v[i].f=t;
            if(t<=p&&p<t+v[i].w)start=i;
            t+=v[i].w;
        }
        assert(t==n&&start>=0);
        if(v[start].w>1){
            int k=start;auto a=v[k];
            vector<Strip> fresh;
            if(p>a.f)fresh.push_back({a.f,a.l,p-a.f,a.symbol});
            fresh.push_back({p,a.l+p-a.f,1,a.symbol});
            if(p+1<a.f+a.w)fresh.push_back({p+1,a.l+p+1-a.f,a.f+a.w-p-1,a.symbol});
            v.erase(v.begin()+k);v.insert(v.begin()+k,fresh.begin(),fresh.end());
            start+=p>a.f;
            int d=fresh.size()-1,j=0;
            for(int i=0;i<z;i++){
                if(order[i]==k)j=i;
                if(order[i]>k)order[i]+=d;
            }
            order.insert(order.begin()+j,d,k);
            for(int i=0;i<=d;i++)order[j+i]=k+i;
            z+=d;
        }
        assert(int(order.size())==z&&int(v.size())==z);
        int j=0;
        for(int k:order){
            auto&u=v[k];int h=u.l+u.w;
            if(j+1<z&&v[j+1].f<=u.l)j++;
            assert(v[j].f<=u.l&&u.l<v[j].f+v[j].w);
            if(v[j].f!=u.l)v[j].h++;
            u.first=j;
            while(j+1<z&&v[j+1].f<h)j++;
            u.sub=j-u.first;
        }
        for(auto&a:v){
            int degree=a.h+2*a.sub;
            if(mode=='I')degree=a.h+a.sub;
            if(mode=='M')degree=a.sub;
            if(mode=='R')degree=0;
            a.h=(degree*128/max(1,a.w-1))*n+n-a.f;
            if(a.w==1)a.h=0x7ffffffe;
        }
        v[start].h=0x7fffffff;
    }
    int arrive(const Strip&u,int x)const{
        int i=u.first,hi=i+u.sub;
        while(i<hi){
            int mid=(i+hi+1)/2;
            if(v[mid].f<=x)i=mid;
            else hi=mid-1;
        }
        return i;
    }
};
struct Answer{
    int lo,hi,to,delta,at,bytes,debt;
};
struct Frame{
    int x,at,left,right,h,release,claim;
};
struct Usage{
    int asks=0,stored=0,issued=0,cover=0,ready=0,maxopen=0,high=0;
    int hits=0,hitbytes=0,one=0,check=0,chf=0,saved=0,released=0;
};
struct Replay{
    Index surface;
    Usage z;
    vector<Frame> frames;
    vector<Answer> pending;
    vector<int> charges;
    std::map<int,Answer> active;
    Bytes out;
    Replay(const Column&c,char key):surface(c,key){}
    int room()const{return frames.back().left+frames.back().right;}
    void debit(int lo){
        if(room()==1){
            auto it=active.find(lo);assert(it!=active.end()&&it->second.debt>0);
            if(!--it->second.debt)active.erase(it);
        }else charges.push_back(lo);
    }
    void install(Answer a){
        auto it=active.lower_bound(a.lo);
        assert(it==active.end()||it->first>=a.hi);
        if(it!=active.begin()){auto q=std::prev(it);assert(q->second.hi<=a.lo);}
        active.emplace_hint(it,a.lo,a);
        z.issued++;z.cover+=a.hi-a.lo;
        z.high=max(z.high,int(active.size()));
        debit(a.lo);
    }
    void narrow(int l,int r){
        auto&f=frames.back();int old=room();
        f.left=min(f.left,l);f.right=min(f.right,r);
        if(old>room()){
            for(int i=f.release;i<int(pending.size());i++){
                assert(pending[i].debt==old);
                install(pending[i]);z.released++;
            }
            pending.resize(f.release);
        }
    }
    void close(int x,int to){
        auto f=frames.back();int w=room();
        for(int i=f.claim;i<int(charges.size());i++){
            auto it=active.find(charges[i]);assert(it!=active.end());
            int&d=it->second.debt;
            d-=w;assert(d>=0);
            if(!d)active.erase(it);
        }
        charges.resize(f.claim);
        pending.resize(f.release);
        frames.pop_back();
        narrow(f.left,f.right);
        if(w<=1)return;
        int bytes=int(out.size())-f.at;
        if(bytes==1){z.one++;return;}
        Answer a{f.x-f.left,f.x+f.right,to,x-f.x,f.at,bytes,w};
        z.stored++;
        if(room()==w){
            pending.push_back(a);z.saved++;
            z.maxopen=max(z.maxopen,int(pending.size()));
        }else install(a);
    }
    int go(){
        auto&v=surface.v;int p=surface.p,x=p,j=surface.start;
        out.reserve(surface.n);frames.push_back({p,0,0,1,v[j].h,0,0});
        for(;;){
            auto&a=v[j];assert(a.f<=x&&x<a.f+a.w);
            while(frames.size()>1&&frames.back().h<=a.h){
                narrow(x-a.f,a.f+a.w-x);
                close(x,j);
            }
            if(x==p&&!out.empty())break;
            z.asks++;
            if(a.w>1){
                z.check++;
                auto it=active.upper_bound(x);
                if(it!=active.begin()){
                    Answer h=std::prev(it)->second;
                    if(x<h.hi){
                        assert(x>=h.lo&&h.at+h.bytes<=int(out.size()));
                        narrow(x-h.lo,h.hi-x);
                        debit(h.lo);
                        int k=out.size();out.resize(k+h.bytes);
                        std::memcpy(out.data()+k,out.data()+h.at,h.bytes);
                        x+=h.delta;j=h.to;z.hits++;z.hitbytes+=h.bytes;
                        continue;
                    }
                }
                frames.push_back({x,int(out.size()),x-a.f,a.f+a.w-x,a.h,int(pending.size()),int(charges.size())});
                z.ready++;z.chf=max(z.chf,int(frames.size()));
            }else assert(frames.size()==1);
            out.push_back(Byte(a.symbol));
            x+=a.l-a.f;j=surface.arrive(a,x);
            assert(int(out.size())<=surface.n);
        }
        assert(frames.size()==1&&pending.empty());
        assert(charges.empty());
        if(int(out.size())==surface.n)assert(active.empty());
        return out.size();
    }
};
}
