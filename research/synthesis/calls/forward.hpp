#pragma once
#include "../chains/paths.hpp"
#include "../retire/retire.hpp"
namespace calls {
using namespace paths;
using debit::Pool;
using debit::Source;
using U=uint64_t;
using I=uint32_t;
struct Arc {
    int first,last; // L owners at the two ends of the original F
    int next=-1,prev=-1;
    int begin=0,count=0;
    int end=-1,landing=-1; // only at head, x or F donor for full word
    int len=0,span=0;
    int beginpos=-1,left=0;
};
struct Call {int id,delta;};
struct Bill {
    U widths=0,heads=0,root=0,links=0,calls=0,probes=0,front=0,tail=0,
      middle=0,binary=0,partial=0,cross=0,extent=0,
      initial=0,fan=0,same=0,displaced=0;
    int depth=0,peak=0,hmax=0,count=0;
};
struct Builder {
    const Order& col;
    vector<Arc> g;
    vector<Call> children;
    vector<int> heads;
    int mark=-1;
    Bill b;
    explicit Builder(const Order& d):col(d),g(d.e.size()){}
    int lower(int k)const{return col.e[k].l;}
    int upper(int k)const{return lower(k)+width(k);}
    int width(int k)const{return col.e[k].w;}
    int lookup(int x,int owner){
        ++b.probes;
        int l=g[owner].first,r=g[owner].last;
        assert(l<=r&&lower(l)<=x&&x<upper(r));
        if(x<upper(l)){++b.front;return l;}
        if(x>=lower(r)){++b.tail;return r;}
        ++b.middle;
        ++l;
        while(l+1<r){
            int m=(l+r)/2;++b.binary;
            if(x<lower(m))r=m;else l=m;
        }
        assert(lower(l)<=x&&x<upper(l));
        return l;
    }
    // Prefix of a chart up to its next equal member or first straddle.
    void atom(int j) {
        int owner=j,h=width(j),x=col.e[j].f;
        auto& a=g[j];
        a.begin=children.size();
        a.len=1;
        int k=a.first,last=-1;
        while(true){
            assert(lower(k)<=x&&x<upper(k));
            if(k==mark||x+h>upper(k)){
                a.end=x;a.landing=owner;
                ++b.cross;
                break;
            }
            if(h==width(k)){
                a.next=k;assert(g[k].prev==-1);
                g[k].prev=j;++b.links;
                break;
            }
            auto& v=g[k];
            // The target of a proper request is necessarily a head.
            assert(v.end>=0&&v.prev<0&&v.span>0);
            int dx=x-lower(k);
            ++a.count;++b.calls;
            b.partial+=dx>0&&dx+h<width(k);
            b.initial+=owner==j&&a.count==1;
            b.same+=last==k;
            last=k;
            children.push_back({k,dx});
            a.len+=v.span;
            owner=v.landing;x=v.end+dx;
            b.displaced+=owner!=k;
            k=lookup(x,owner);
        }
        b.peak=std::max(b.peak,a.count);
    }
    void layer(const vector<int>& indices){
        ++b.widths;
        for(int j:indices)atom(j);
        if(width(indices[0])==1){
            // Do not order the singleton path here. The marked lap
            // supplies its extent and both ends.
            assert(g[mark].prev<0);
            heads.push_back(mark);++b.heads;
            b.extent+=col.n;b.root=indices.size();
            g[mark].span=col.n;g[mark].end=col.p;
            return;
        }
        for(int j:indices)if(g[j].prev<0){
            heads.push_back(j);
            auto& a=g[j];
            int t=0;
            for(int i=j;;i=g[i].next){
                ++t;a.span+=g[i].len;
                if(g[i].next<0){
                    a.end=g[i].end;a.landing=g[i].landing;
                    break;
                }
            }
            assert(a.end>=0);
            ++b.heads;
            b.extent+=a.span;b.hmax=std::max(b.hmax,t);

        }
    }
    void build(bool reverse=false,int cut=0) {
        // Counting by width, prior to any lettering in the actual sweep.
        vector<vector<int>> bucket;
        int maxw=0;
        for(auto& a:col.e)maxw=std::max(maxw,a.w);
        bucket.resize(maxw+1);
        int j=0;
        for(int k:col.F) {
            auto& a=col.e[k];
            if(a.l==col.p)mark=k;
            auto& v=g[k];v.left=a.w;
            while(upper(j)<=a.f)++j;
            v.first=j;
            while(upper(j)<a.f+a.w)++j;
            v.last=j;
            bucket[a.w].push_back(k);
        }
        for(int h=maxw;h>cut;--h)if(!bucket[h].empty()){
            if(reverse)std::reverse(bucket[h].begin(),bucket[h].end());
            layer(bucket[h]);
        }
        if(cut>0){assert(b.calls==children.size()&&b.cross==b.heads);return;}
        assert(g[mark].span==col.n&&heads.back()==mark);
        assert(b.heads+b.links==col.e.size()&&b.calls==children.size()&&b.cross==b.heads);
    }
    // Audit the invocation tilings and destinations independently.
    void cover(){
        vector<int> exposed(col.n,0),degree(g.size());
        for(int j:col.L){
            auto& a=g[j];int h=width(j),x=col.e[j].f;
            for(int u=0;u<a.count;u++){
                auto v=children[a.begin+u];
                assert(width(v.id)>h&&g[v.id].prev<0&&x==lower(v.id)+v.delta);
                ++degree[v.id];
                int y=lower(v.id)+v.delta;
                assert(y+h<=upper(v.id));
                for(int i=y;i<y+h;++i)assert(!exposed[i]++);
                x=g[v.id].end+v.delta;
            }
            if(a.next>=0){
                assert(x==lower(a.next)&&width(a.next)==h);
                for(int i=x;i<x+h;++i)assert(!exposed[i]++);
            }else assert((x==col.p&&h==1)||x+h>upper(lookup_const(x)));
        }
        for(int j:col.L) {
            if(g[j].prev<0&&j!=mark) {
                assert(degree[j]>=2);
                b.fan+=degree[j];b.count=std::max(b.count,degree[j]);
            }else assert(!degree[j]);
        }
        for(int x=0;x<col.n;++x)assert(exposed[x]==(x!=col.p));
    }
    int lookup_const(int x)const{
        auto r=std::upper_bound(col.e.begin(),col.e.end(),x,[](int t,const Edge& e){return t<e.l;});
        return int(r-col.e.begin())-1;
    }
    template<int W> void eval(int head,Pool<W>& q,int incoming,int depth=0){

        int start=q.end,h=width(head);
        auto& a=g[head];
        assert(h>=incoming&&a.prev<0&&a.left>=incoming);
        a.left-=incoming;
        if(a.beginpos>=0) {
            q.transfer(a.beginpos,a.span,incoming,a.left==0);
            return;
        }
        b.depth=std::max(b.depth,depth);
        if(head!=mark)q.open_frame(a.left);
        for(int j=head;j>=0;j=g[j].next){
            auto& t=g[j];
            q.transfer(-1,1,h,false,col.e[j].word-1);
            for(int u=0;u<t.count;u++)eval(children[t.begin+u].id,q,h,depth+1);
        }
        if(head!=mark)q.close_frame(a.left);
        assert(q.end==start-a.span);
        a.beginpos=q.end;
    }
    void verify(const Column& c){
        Source u;u.primary=c.primary;u.n=c.n;u.id=mark;
        int x=0;
        for(int j:col.L){
            auto& t=col.e[j];
            u.strips.push_back({t.l,t.f,t.w,t.word-1,-1,0});
            while(x<t.l+t.w){u.page.push_back(j);x+=16;}
        }
        u.strips.push_back({u.n,-1,0,-1,-1,0});
        Pool<32> q(u.n),r(u.n);
        u.write<true>(q);
        eval(mark,r,1);
        assert(r.end==0&&r.live==0&&r.c.calls==q.c.calls&&r.output==q.output&&q.c.area==r.c.area&&r.c.peak==q.c.peak);
        assert(q.c.opens==b.heads-1&&q.c.calls+q.c.opens==b.calls);
        for(int j:col.L){
            auto& a=u.strips[j];
            assert((j!=mark&&g[j].prev<0)==bool(a.len));
            if(a.len)assert(a.to==g[j].end&&a.len==g[j].span&&a.start==g[j].beginpos&&g[j].left==0);
        }
        auto d=diag::Dense(c);int p=c.primary;
        for(Byte a:r.output){assert(a==d.f[p]);p=d.psi[p];}
        assert(d.period==c.n);
    }
};
}
