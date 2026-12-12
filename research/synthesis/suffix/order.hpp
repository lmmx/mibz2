#pragma once
#include "sweep.hpp"
namespace directions {
using namespace suffix;
struct Arc {int x,y,w,c;};
struct Order {
    int n=0,p=-1,o=0;
    vector<Arc> a;
    vector<int> y;
    void add(int w,int c){a.push_back({n,-1,w,c});n+=w;}
    void image(int j,int& k){
        y.push_back(j);a[j].y=k;k+=a[j].w;
    }
    int r()const{return a.size();}
    void check(const Book& b)const{
        assert(n>0&&int(y.size())==r()&&p>=0&&p<n);
        int x=0,z=0;
        for(int i=0;i<r();i++){
            auto f=a[i],g=a[y[i]];
            assert(f.x==x&&g.y==z&&f.w>0);
            if(x<=p&&p<x+f.w)assert(o>=0&&o<b.len(f.c));
            x+=f.w;z+=g.w;
        }
        assert(x==n&&z==n);
    }
    static Order make(const ColumnWord& u){
        Order t;t.p=u.p;t.o=u.offset;t.n=u.n;
        vector<int> x(u.size.size()+1),h(x.size());
        std::partial_sum(u.size.begin(),u.size.end(),x.begin()+1);
        for(auto v:u.runs)++h[v.a+1];
        std::partial_sum(h.begin(),h.end(),h.begin());
        t.a.resize(u.runs.size());int k=0;
        for(auto v:u.runs){
            int j=h[v.a]++;
            t.a[j]={x[v.a],k,v.w,u.value[v.a]};t.y.push_back(j);
            k+=v.w;x[v.a]+=v.w;
        }
        return t;
    }
    void mirror(){
        for(auto& v:a){v.x=n-v.x-v.w;v.y=n-v.y-v.w;}
        std::reverse(a.begin(),a.end());std::reverse(y.begin(),y.end());
        for(auto& j:y)j=r()-1-j;
        p=n-1-p;
    }
};
struct Profile {
    int step=0,carry=0,unit=0,ready=0,split=0,peak=0,live=0,longest=0;
    int skip=0,shortened=0,powers=0,cut=0,fixed=0,charge=0;
};
struct Slot {int target=-1,next=-1,w=0,c=0,range=-1,depth=0;};
struct List {int head=-1,end=-1;};
struct Sweep {
    Profile b;Book& book;
    const Order& g;Order h;
    vector<List> q; // one queue per negative strip or output list per positive strip
    vector<Slot> v;
    int toehold=-1,len=0;
    Sweep(Book& d,const Order& g):book(d),g(g),q(g.r()){}
    int fresh(int x,int k){
        int i=v.size();
        v.push_back({-1,-1,k,g.a[x].c,-1,1});
        if(q[x].head<0)q[x].head=i;
        else v[q[x].end].target=i;
        q[x].end=i;
        return i;
    }
    // Divide the terminal slot IN PLACE, also dividing this queue's
    // front. No delivery address is assigned to a word at this stage.
    int take(int x,int& k){
        auto& z=q[x];int j=z.head;
        assert(j>=0);
        Slot u=v[j];
        if(u.w>k){
            int t=v.size();
            v.push_back(u);v[t].w-=k;
            v[j].target=t;v[j].w=k;
            if(z.end==j)z.end=t;
            z.head=t;
            ++b.split;
            if(j==toehold&&mark>=k){toehold=t;mark-=k;}
        }else{
            k=u.w;
            z.head=u.next;if(z.head<0)z.end=-1;
            --b.live;
        }
        v[j].c=book.pair(g.a[x].c,u.c);++b.carry;++v[j].depth;
        return j;
    }
    void send(int y,int j){
        auto& z=q[y];
        v[j].next=-1;
        if(z.end<0)z.head=j;else v[z.end].next=j;
        z.end=j;
        ++b.live;b.peak=std::max(b.peak,b.live);
    }
    int mark=0;
    Order run(){
        int x=0,y=0;
        for(int i=0;i<g.n;){
            int z=g.y[y];auto s=g.a[x],t=g.a[z];
            int k=std::min(s.x+s.w,t.y+t.w)-i;
            assert(k>0);
            bool rising=s.y>=s.x,arriving=t.y>=t.x;
            int j=rising?fresh(x,k):take(x,k);
            ++b.step;b.unit+=k==1;b.longest=std::max(b.longest,v[j].depth);
            if(i<=g.p&&g.p<i+k){
                assert(toehold<0);toehold=j;mark=g.p-i;len=book.len(v[j].c);
            }
            if(arriving){
                if(j==toehold){h.p=h.n+mark;h.o=g.o+book.len(v[j].c)-len;}
                ++b.ready;v[j].range=h.r();
                h.add(k,v[j].c);
            }else send(z,j);
            i+=k;
            if(i==s.x+s.w)++x;
            if(i==t.y+t.w)++y;
        }
        int k=0;
        for(int x:g.y)if(g.a[x].x<=g.a[x].y){
            for(int j=q[x].head;j>=0;j=v[j].target){
                assert(v[j].range>=0);
                h.image(v[j].range,k);
            }
        }
        assert(k==h.n&&int(v.size())==h.r()&&!b.live);
        return std::move(h);
    }
};
// Restrict to starts of equal-strip powers. Each original image
// contributes at most two fragments, reversed in image order.
inline Order power(const Order& g,Book& d,Profile& b){
    Order h;vector<int> first(g.r()+1);
    auto times=[&](int c,int j){
        ++b.powers;int y=0;
        while(j){
            if(j&1)y=d.pair(c,y);
            j>>=1;if(j)c=d.pair(c,c);
        }
        return y;
    };
    for(int i=0;i<g.r();i++){
        auto s=g.a[i];first[i]=h.r();
        int len=std::abs(s.y-s.x),offset=g.p-s.x;
        bool mark=0<=offset&&offset<s.w;
        if(!len||len>=s.w){
            if(mark){h.p=h.n+offset;h.o=g.o;}
            h.add(s.w,s.c);continue;
        }
        bool up=s.x<s.y;
        int k=s.w/len,m=s.w%len;
        if(mark){
            int j=(up?offset:s.w-1-offset)/len;
            int a=up?offset%len:len-1-(s.w-1-offset)%len;
            h.p=h.n+a;h.o=j*d.len(s.c)+g.o;
        }
        if(up&&m)h.add(m,times(s.c,k+1));
        h.add(len-m,times(s.c,k));
        if(!up&&m)h.add(m,times(s.c,k+1));
    }
    first.back()=h.r();int x=0;
    for(auto i:g.y)for(int q=first[i+1];q-->first[i];)h.image(q,x);
    return h;
}
// Skip every exact source/image match. Keep one block if all
// match. For the single-lap path, a proper cycle cannot be lost.
inline Order exact(const Order& g,Book& d,Profile& b){
    vector<int> dest(g.r(),-1),end(g.r(),-1);
    int j=0,cells=0;
    for(int i=0;i<g.r();i++){
        while(g.a[g.y[j]].y<g.a[i].x&&j+1<g.r())++j;
        Arc v=g.a[g.y[j]],u=g.a[i];
        if(v.y!=u.x){++b.charge;continue;}
        if(v.w==u.w){dest[g.y[j]]=i;++cells;}
    }
    if(cells==g.r())dest[g.y[0]]=-1;
    vector<bool> removed(g.r());
    for(int x:dest)if(x>=0)removed[x]=true;
    Order h;
    int steps=0;
    for(int i=0;i<g.r();i++)if(!removed[i]){
        int w=g.a[i].w,c=0,z=i;
        for(;;){
            auto a=g.a[z];
            if(++steps>g.r())return {};
            if(g.p>=a.x&&g.p<a.x+w){h.p=h.n+g.p-a.x;h.o=d.len(c)+g.o;}
            c=c?d.pair(c,a.c):a.c;
            if(dest[z]<0)break;
            z=dest[z];++b.skip;
        }
        end[z]=h.r();h.add(w,c);
    }
    if(steps!=g.r())return {};
    int k=0;
    for(int i:g.y)if(end[i]>=0)h.image(end[i],k);
    return h;
}
}
