#pragma once
#include "../suffix/sweep.hpp"
namespace frozen {
using namespace suffix;
struct Meter {
    int initial=0,vertices=0,edges=0,slots=0,joined=0,paths=0,price=0;
    int waves=0,retry=0,test=0,cells=0,propose=0,refresh=0,multi=0;
    int common=0,scans=0,singles=0,finds=0,probes=0,again=0,moves=0,backs=0;
    int peak=0,rank=0,look=0,deep=0,ready=0;
};
using U=uint64_t;
inline U mask(int k){return (U(1)<<k)-1;}
struct Strip {int x,other;};
struct Axis {
    vector<Strip> list;
    vector<U> bits;
    vector<int> base;
    int rank(int x)const{
        return base[x>>6]+__builtin_popcountll(bits[x>>6]&mask(x&63));
    }
    int index(int x)const{
        return rank(x+1)-1;
    }
    bool cut(int x)const{return (bits[x>>6]>>(x&63))&1;}
    int project(int x)const{
        auto a=list[index(x)];return x+a.other-a.x;
    }
    void make(int n){
        bits.resize((n>>6)+1);
        int z=-1;
        for(auto e:list){assert(e.x>z);bits[e.x>>6]|=U(1)<<(e.x&63);z=e.x;}
        int p=0;
        for(auto u:bits){base.push_back(p);p+=__builtin_popcountll(u);}
        assert(p==int(list.size()));
        list.push_back({n,n});
    }
};
struct Vertex {
    int l,f,w,word;
    int at(int s)const{return s?f:l;}
};
// L coordinate is list 0. F is list 1. Scan L, send to F by
// stable per-letter counts, refining at bucket changes and mark.
struct Initial {
    Axis a[2];
    vector<Vertex> v;
    vector<int> number;
    int n,p;
    explicit Initial(const ColumnWord& u):n(u.n),p(u.p){
        vector<int> b(u.size.size()+1),count(b.size());
        std::partial_sum(u.size.begin(),u.size.end(),b.begin()+1);
        auto y=b;int i=0,h=0;vector<int> id;
        for(int j=0;j<int(u.size.size());j++)v.push_back({b[j],b[j],u.size[j],u.value[j]});
        for(auto z:u.runs){
            while(z.w){
                while(b[h+1]<=i)++h;
                int k=std::min(z.w,b[h+1]-i);
                if(i==p)k=1;else if(i<p)k=std::min(k,p-i);
                a[0].list.push_back({i,y[z.a]});++count[z.a+1];id.push_back(z.a);
                i+=k;y[z.a]+=k;z.w-=k;
            }
        }
        assert(i==n);
        std::partial_sum(count.begin(),count.end(),count.begin());
        a[1].list.resize(a[0].list.size());number.resize(a[0].list.size());
        int k=0;
        for(auto e:a[0].list){
            int c=id[k++];
            number[count[c]]=k-1;a[1].list[count[c]++]={e.other,e.x};
        }
        for(auto& s:a)s.make(n);
    }
};
// Hierarchical bitmap. Only insertions. Bits belonging to a retired
// interval do not have to be removed.
struct Directory {
    vector<int> id;
    vector<vector<U>> m;
    explicit Directory(int n):id(n,-1){
        for(int k=(n+63)/64;;k=(k+63)/64){
            m.emplace_back(k,0);if(k==1)break;
        }
    }
    void add(int x,int i){
        id[x]=i;
        for(auto& z:m){
            U& q=z[x>>6];U old=q;q|=U(1)<<(x&63);
            if(old)break;
            x>>=6;
        }
    }
    int prev(int x,Meter& b)const{
        ++b.finds;
        int h=0;
        for(;;){
            ++b.probes;
            U v=m[h][x>>6]&(UINT64_MAX>>(63-(x&63)));
            if(v){
                x=(x&~63)+63-__builtin_clzll(v);
                break;
            }
            x=(x>>6)-1;++h;assert(x>=0);
        }
        while(h--){
            ++b.probes;
            x=x*64+63-__builtin_clzll(m[h][x]);
        }
        assert(id[x]>=0);return id[x];
    }
};
struct Link {int l,f;};
struct Path {int id,t;};
struct Network {
    const Initial& in;
    const Axis *a;
    Directory d[2];
    vector<Vertex> v;
    Book words;
    Meter b;
    vector<Link> pending;
    vector<int> heads;
    vector<Path> path;
    int p;
    bool closed=false;
    explicit Network(const Initial& u,bool empty=false):in(u),a(u.a),d{Directory(u.n),Directory(u.n)},p(u.p){
        b.initial=b.edges=a[0].list.size()-1;b.slots=in.n;
        if(empty)return;
        v.reserve(b.initial*2);
        for(auto e:u.v)start(e);
    }
    int start(Vertex z){
        int i=v.size();v.push_back(z);++b.vertices;
        d[0].add(z.l,i);d[1].add(z.f,i);return i;
    }
    void push(int l,int f){
        if(l==p)return;
        int i=d[0].id[l],j=d[1].id[f];
        if(i<0||j<0||v[i].w!=v[j].w)return;
        pending.push_back({l,f});++b.propose;
        b.peak=std::max(b.peak,int(pending.size()));
    }
    // A full edge has no original internal cut and the opposite
    // interval with the same endpoints is itself a live vertex side.
    void expose(int i){
        auto z=v[i];
        ++b.refresh;
        for(int s:{0,1}){
            auto& t=a[s];int x=z.at(s);
            int j=t.index(x);++b.rank;
            if(t.list[j+1].x<x+z.w)continue;
            int y=x+t.list[j].other-t.list[j].x;
            if(s)push(y,x);else push(x,y);
        }
    }
    int separate(int i,int k){
        auto z=v[i];assert(k>0&&k<z.w);
        v[i].w=k;z.l+=k;z.f+=k;z.w-=k;
        return start(z);
    }
    // All common internal boundaries of a fresh product are price one.
    void coincide(int i){
        auto z=v[i];int x=z.l,y=z.f;
        int u=a[0].index(x)+1,h=a[1].index(y)+1;b.rank+=2;
        int left=0;
        for(;;){
            int l=a[0].list[u].x-x,f=a[1].list[h].x-y;
            if(l>=z.w||f>=z.w)break;
            ++b.scans;
            if(l<f){++u;continue;}
            if(f<l){++h;continue;}
            ++b.price;++b.paths;++b.common;
            int next=separate(i,l-left);expose(i);i=next;left=l;
            ++u;++h;
        }
        expose(i);
    }
    // Eliminate all full matches. The surviving L interval of j and
    // F interval of i never move. The other two intervals retire.
    void glue(bool eager){
        while(!pending.empty()&&!closed){
            auto e=pending.back();pending.pop_back();
            int i=d[0].id[e.l],j=d[1].id[e.f];
            if(i<0||j<0||v[i].w!=v[j].w){++b.again;continue;}
            if(i==j){closed=true;return;}
            auto x=v[i];auto& y=v[j];
            assert(x.l==e.l&&y.f==e.f&&a[0].project(x.l)==y.f);
            d[0].id[e.l]=d[1].id[e.f]=-1;
            y.word=words.pair(y.word,x.word);y.f=x.f;
            d[1].id[y.f]=j;v[i].w=0;
            --b.edges;--b.vertices;b.slots-=y.w;++b.joined;
            if(eager)coincide(j);else expose(j);
        }
    }
    void first(){
        for(int i=0;i<int(in.v.size());i++)coincide(i);
        glue(true);unpaid();
    }
    void unpaid(){
        for(auto z:v)if(z.w>1){
            int u=a[0].index(z.l)+1;++b.rank;
            while(a[0].list[u].x<z.l+z.w)heads.push_back(a[0].list[u++].x);
        }
        assert(closed||int(heads.size())==b.edges-b.vertices);
    }
    bool trace(int x,int k){
        path.clear();
        for(int i=1;i<=k;i++){
            int j=d[0].prev(x,b);auto z=v[j];
            int t=x-z.l;assert(0<t&&t<z.w);
            path.push_back({j,t});++b.test;
            if(a[1].cut(z.f+t))return true;
            if(i<k){x=a[1].project(z.f+t);++b.rank;}
        }
        return false;
    }
    void open(){
        ++b.paths;b.price+=path.size();b.edges+=int(path.size())-1;
        if(path.size()>1)++b.multi;
        // Different visits to the same vertex need not be consecutive.
        for(int i=0;i<int(path.size());i++)for(int j=i+1;j<int(path.size());j++)
            if(path[i].id==path[j].id&&path[j].t>path[i].t)std::swap(path[i],path[j]);
        int old=v.size();
        for(auto x:path)separate(x.id,x.t);
        for(auto x:path)expose(x.id);
        for(int j=old;j<int(v.size());j++)expose(j);
    }
    void sweep(int k){
        for(;;){
            int next=0;bool did=false;++b.waves;
            for(auto x:heads){
                if(trace(x,k)){
                    open();glue(false);did=true;
                    if(closed)return;
                }else{heads[next++]=x;++b.retry;}
            }
            heads.resize(next);
            if(!did||!next)break;
        }
        assert(int(heads.size())==b.edges-b.vertices);
    }
    int root()const{
        if(b.slots!=1||closed)return -1;
        int i=d[0].id[p];assert(i>=0&&v[i].w==1);
        return v[i].word;
    }
};
}
