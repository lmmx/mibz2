#pragma once
#include "../suffix/sweep.hpp"

namespace grove {
using namespace suffix;
using Strip=suffix::Run;
struct Meter {
    int steps=0,roots=0,nodes=0,leaves=0,unary=0,dead=0,straight=0,depth=0;
    int peak=0,raw=0,head=0,order=0,choices=0,branch=0,minimal=0,divided=0;
    int moments=0,marked=0,tops=0,paths=0;
    long long weighted=0;
};
struct Input {
    const vector<Strip>& r;
    int i=0,used=0;
    explicit Input(const ColumnWord& u):r(u.runs){}
    template<class Consume> void pull(int w,Consume take){
        while(w){
            auto t=r.at(i);
            int k=std::min(t.w-used,w);
            take(t.a,k);w-=k;used+=k;
            if(used==t.w){++i;used=0;}
        }
    }
};
// Negative child ~a names a leaf, taken in order of visits to it.
// All edges are lists of choices in parent order. Positions and
// successor ranks are not stored on individual choices.
struct Row {int first=0,last=0;};
struct Router {
    vector<Strip> e;
    vector<Row> v;
    int root=-1;
    int fresh(){v.emplace_back();return int(v.size())-1;}
    void begin(int i){v[i].first=v[i].last=e.size();}
    void add(int i,int a,int w){
        if(v[i].last>v[i].first&&e.back().a==a)e.back().w+=w;
        else{e.push_back({a,w});++v[i].last;}
    }
    // Replace all unbranched paths. Children have larger creation
    // numbers than parents. The top is created first and filled last.
    void trim(Meter& b){
        vector<int> change(v.size()),depth(v.size());
        Router t;
        for(int i=int(v.size())-1;i>=0;i--){
            auto r=v[i];
            assert(r.first<r.last);
            if(r.last==r.first+1){
                int a=e[r.first].a;
                change[i]=a<0?a:change[a];depth[i]=a<0?0:depth[a];
                ++b.unary;b.dead+=a<0;continue;
            }
            int j=t.fresh();t.begin(j);change[i]=j;
            int w=0,d=0;
            for(int k=r.first;k<r.last;k++){
                auto c=e[k];w+=c.w;
                if(c.a>=0){
                    assert(i==root||c.a>i);
                    d=std::max(d,depth[c.a]);
                    c.a=change[c.a];
                }
                t.add(j,c.a,c.w);
            }
            depth[i]=d+1;b.weighted+=w;
            assert(t.v[j].last-t.v[j].first==r.last-r.first);
        }
        t.root=change[root];b.depth=depth[root];b.choices=t.e.size();b.branch=t.v.size();
        *this=std::move(t);
    }
    void mirror(int sigma){
        for(auto r:v)std::reverse(e.begin()+r.first,e.begin()+r.last);
        for(auto& s:e)if(s.a<0)s.a=~(sigma-1-(~s.a));
        if(root<0)root=~(sigma-1-(~root));
    }
};
struct Item {
    int w=0,word=0,at=-1;
};
struct Line {int at=-1,total=0,read=0;vector<int> v;};
// Observe L by queries for consecutive marginals. The visitor may
// receive input in any order within a query when trace is false.
struct Inventory {
    Book& book;
    ColumnWord out;
    Router t;
    Meter b;
    vector<Item> parts;
    vector<Line> queue;
    vector<int> child,reset;
    vector<Strip> top;
    int live=0,offset=-1,p=-1,owner=-1;
    explicit Inventory(Book& d):book(d){}
    template<bool trace,class Feed>
    void run(const ColumnWord& f,Feed& feed){
        int d=f.size.size(),base=0;
        queue.resize(d);child.assign(d,-1);
        if(trace)t.root=t.fresh();
        auto create=[&](int a,int tail){
            int id=parts.size();
            parts.push_back({0,book.pair(f.value[a],tail),-1});
            if(trace){int j=t.fresh();assert(id+1==j);}
            return id;
        };
        for(int a=0;a<d;a++){
            auto& q=queue[a];
            int left=f.size[a];
            while(left){
                bool terminal=q.read==int(q.v.size());
                int i;
                if(terminal){
                    assert(q.at<0);
                    q.at=i=create(a,0);parts[i].w=left;
                    ++b.roots;
                }else{
                    i=q.v[q.read++];--live;
                }
                auto s=parts[i];
                assert(s.w<=left&&s.w>0);
                int stops=0,label=out.value.size();
                if(trace)t.begin(i+1);
                bool hit=false;
                auto take=[&](int c,int w){
                    ++b.steps;
                    if(c<a||(c==a&&terminal)){
                        if(hit){p=out.n+stops;owner=label;}
                        if(trace){
                            t.add(i+1,~label,w);
                            if(!top.empty()&&top.back().a==c)top.back().w+=w;
                            else top.push_back({c,w});
                        }
                        stops+=w;
                    }else{
                        int& j=child[c];
                        if(j<0){
                            j=create(c,s.word);reset.push_back(c);
                            queue[c].v.push_back(j);++live;b.peak=std::max(b.peak,live);
                        }
                        if(trace)t.add(i+1,j+1,w);
                        if(hit)parts[j].at=parts[j].w;
                        parts[j].w+=w;
                    }
                    if(hit)++b.marked;
                };
                if(base<=f.p&&f.p<base+s.w){
                    assert(offset<0&&s.at<0);
                    s.at=f.p-base;offset=book.len(s.word);
                }
                if(s.at<0)feed.pull(s.w,take);
                else{
                    if(s.at)feed.pull(s.at,take);
                    hit=true;feed.pull(1,take);hit=false;
                    if(s.at+1<s.w)feed.pull(s.w-s.at-1,take);
                }
                if(stops){
                    out.size.push_back(stops);out.value.push_back(s.word);
                    out.n+=stops;
                }
                for(int c:reset)child[c]=-1;
                reset.clear();
                left-=s.w;base+=s.w;
            }
        }
        assert(base==f.n&&!live&&owner>=0&&p>=0&&p<out.n);
        out.p=p;out.offset=f.offset+book.len(out.value[owner])-offset;
        b.nodes=parts.size();b.leaves=out.size.size();
        if(trace){
            b.raw=t.e.size();b.head=top.size();
            t.begin(t.root);
            for(auto r:top){
                assert(queue[r.a].at>=0);
                t.add(t.root,queue[r.a].at+1,r.w);
            }
            t.trim(b);
        }
    }
};
// Demand one run stream by walking the choice lists. A repeated
// request at the head must resume exactly where the last one ended.
struct Expand {
    const Router& t;
    vector<int> i,u;
    long long calls=0,words=0,pieces=0;
    explicit Expand(const Router& t):t(t),u(t.v.size()){
        for(auto a:t.v)i.push_back(a.first);
    }
    template<class Consume> void take(int j,int w,Consume& emit){
        while(j>=0){
            ++calls;words+=w;
            auto r=t.e.at(i[j]);
            int k=std::min(w,r.w-u[j]);
            if((u[j]+=k)==r.w){++i[j];u[j]=0;}
            if(k==w)j=r.a;
            else{take(r.a,k,emit);w-=k;}
        }
        ++pieces;emit(~j,w);
    }
    template<class Consume> void pull(int w,Consume emit){take(t.root,w,emit);}
    void check()const{for(int j=0;j<int(t.v.size());j++)assert(!u[j]&&i[j]==t.v[j].last);}
    void flat(ColumnWord& z){
        int m=z.n;z.n=0;
        pull(m,[&](int a,int w){z.add(a,w);});
        check();assert(z.n==m&&pieces==int(z.runs.size()));
    }
};
}
