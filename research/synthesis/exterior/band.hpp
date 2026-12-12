#pragma once
#include "../frozen/core.hpp"
#include "../dilate/repair.hpp"
#include <map>
namespace exterior {
using namespace suffix;
using frozen::Vertex;
using frozen::Path;
using diag::Wire;
struct Bill {
    int seeds=0,seen=0,paid=0,rank=0,find=0,retries=0,passes=0;
    int cut=0,joins=0,maxgap=0,largest=0,nodes=0,edges=0,area=0;
    int at1=0,first=0,live=0,band=0,longest=0,empty=0,skips=0;
    int calls=0,offered=0;
};
struct End {int x,next,other,word;};
struct Seed {int s,x;};
struct Contact {int l,f,word;};
struct Index {
    vector<End> e;
    std::map<int,int> id;
    int prior(int x,Bill& b)const{
        ++b.rank;
        auto w=std::upper_bound(e.begin(),e.end(),x,[](int k,const End& a){return k<a.x;});
        return w-e.begin()-1;
    }
    // A retired start has value -1, distinct from no historical start.
    int exact(int x,Bill& b)const{
        ++b.find;
        auto t=id.find(x);
        return t==id.end()?-2:t->second;
    }
    int owner(int x,Bill& b)const{
        ++b.find;
        auto k=id.upper_bound(x);assert(k!=id.begin());--k;
        if(k->first==x)return -1;
        assert(k->second>=0);return k->second;
    }
};
struct Bands {
    Index a[2];
    vector<Vertex> v;
    Book book;
    vector<Seed> seeds;
    vector<Contact> pending;
    vector<Path> path;
    int n,m;
    Bill b;
    bool closed=false;
    explicit Bands(int rows,const vector<Wire>& w):n(rows),m(n){
        b.edges=w.size();b.area=n;
        for(auto e:w){
            a[0].e.push_back({e.l,e.l+e.w,e.f,e.a+1});
            a[1].e.push_back({e.f,e.f+e.w,e.l,e.a+1});
            m-=e.w;
        }
        assert(0<=m&&m<=n);
        for(int s:{0,1}){
            auto& t=a[s].e;
            if(s)std::sort(t.begin(),t.end(),[](auto x,auto y){return x.x<y.x;});
            int q=0;
            for(auto e:t){
                assert(q<=e.x&&e.x<e.next&&e.next<=n);
                if(e.x>q)seeds.push_back({s,e.x});
                if(e.next<n)seeds.push_back({s,e.next});
                q=e.next;
            }
        }
        b.seeds=seeds.size();
        start({0,0,n,0});expose(0);
    }
    int start(Vertex z){
        int i=v.size();v.push_back(z);++b.nodes;
        a[0].id[z.l]=i;a[1].id[z.f]=i;return i;
    }
    void expose(int i){
        auto z=v[i];++b.calls;
        for(int s:{0,1}){
            int x=z.at(s);
            int j=a[s].prior(x,b);
            if(j<0)continue;
            auto u=a[s].e[j];
            if(x+z.w>u.next)continue;
            int y=x+u.other-u.x;
            int k=a[!s].exact(y,b);
            if(k<0||v[k].w!=z.w)continue;
            ++b.offered;
            pending.push_back({s?y:x,s?x:y,u.word});
        }
    }
    int pair(int x,int y){return x?book.pair(x,y):y;}
    void glue(){
        while(!pending.empty()){
            auto e=pending.back();pending.pop_back();
            int i=a[0].exact(e.l,b),j=a[1].exact(e.f,b);
            if(i<0||j<0||v[i].w!=v[j].w)continue;
            if(i==j){closed=true;return;}
            auto x=v[i];auto& y=v[j];
            assert(x.l==e.l&&y.f==e.f);
            a[0].id[e.l]=a[1].id[e.f]=-1;
            y.word=pair(pair(y.word,e.word),x.word);y.f=x.f;
            a[1].id[y.f]=j;v[i].w=0;
            --b.edges;--b.nodes;b.area-=y.w;++b.joins;
            expose(j);
        }
    }
    // Scan in either direction. A seed is an actual endpoint. The
    // other end of its connection can be strictly inside empty space.
    int trace(Seed u,int k){
        path.clear();
        int s=u.s,x=u.x;
        for(int h=1;h<=k;h++){
            int i=a[s].owner(x,b);
            if(i<0){assert(h==1);return -1;}
            auto z=v[i];int t=x-z.at(s);
            assert(0<t&&t<z.w);path.push_back({i,t});++b.seen;
            int y=z.at(!s)+t;
            int j=a[!s].prior(y,b);
            if(j<0)return h;
            auto e=a[!s].e[j];
            if(y==e.x||y>=e.next)return h;
            x=y+e.other-e.x;
        }
        return 0;
    }
    void cut(int h){
        ++b.paid;b.cut+=h;b.edges+=h-1;
        b.maxgap=std::max(b.maxgap,h);
        std::sort(path.begin(),path.end(),[](Path u,Path v){
            return u.id==v.id?u.t>v.t:u.id<v.id;
        });
        int old=int(v.size());
        for(auto r:path){
            auto z=v[r.id];
            assert(r.t>0&&r.t<z.w);
            v[r.id].w=r.t;z.l+=r.t;z.f+=r.t;z.w-=r.t;
            start(z);
        }
        int prev=-1;
        for(auto r:path)if(prev!=r.id){prev=r.id;expose(r.id);}
        for(unsigned i=old;i<v.size();i++)expose(i);
        glue();
    }
    bool sweep(int k){
        ++b.largest;
        for(;;){
            int next=0;bool did=false;++b.passes;
            for(auto u:seeds){
                int h=trace(u,k);
                if(h<0){++b.skips;continue;}
                if(h>0){
                    cut(h);
                    if(closed)return false;
                    did=true;
                }else{seeds[next++]=u;++b.retries;}
            }
            seeds.resize(next);
            if(!did||!next)return true;
        }
    }
    bool run(){
        glue();
        if(closed)return false;
        for(int k=1;;k=k<8?k+1:2*k){
            if(!sweep(k))return false;
            if(k==1){b.at1=b.joins;b.first=b.paid;b.live=b.edges;}
            if(seeds.empty())break;
            if(k>=n)return false;
        }
        if(b.edges||b.area!=m)return false;
        int area=0;
        for(auto z:v)if(z.w){
            ++b.band;b.empty+=!z.word;int h=book.len(z.word);
            b.longest=std::max(b.longest,h);area+=h*z.w;
        }
        assert(b.band==b.nodes&&area==n-m);
        assert(b.band==b.paid+1-int(a[0].e.size()));
        return true;
    }
    // The returned positions on each side are the two ordinal
    // coordinates on the respective exteriors.
    vector<Vertex> table()const{
        vector<Vertex> t;
        for(auto z:v)if(z.w)t.push_back(z);
        for(int s:{1,0}){
            std::sort(t.begin(),t.end(),[&](auto x,auto y){return x.at(s)<y.at(s);});
            int i=0;
            for(auto& z:t){
                int& x=s?z.f:z.l;
                assert(x>=i);x=i;i+=z.w;
            }
            assert(i==m);
        }
        return t;
    }
};
}
