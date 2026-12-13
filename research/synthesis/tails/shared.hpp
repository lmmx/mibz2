#pragma once
#include "../addresses/defer.hpp"
namespace fixed_end{
using namespace deferred;
struct Gate {
    Answer a;
    int via,last,from;
};
struct Counts{
    long parts=0,full=0,partial=0,refined=0,cover=0,pages=0,cells=0,built=0,written=0;
    long terms=0,delegated=0,raw=0,ask=0,rawhit=0,fast=0,fastwide=0,fresh=0,freshwide=0;
    long test=0,checked=0,indirect=0,zoom=0,slot=0,slots=0,local=0;
    long landing=0,potential=0,skip=0,surprise=0,duplicate=0,saved=0;
};
struct Cell {int lo,code;};
template<int K> struct Map{
    Counts c;
    vector<Gate> gates;
    // L ordering. back takes the old literal index to this ordering.
    vector<Cell> spans;
    vector<int> back,page,words;
    const int n;
    Map(const Index&s,const Column&t):n(s.n){
        gates.push_back({{},-1,-1,-1});
        // Restore the original order released by Index.
        int f[257]={};for(auto&v:s.v)f[v.symbol+1]++;
        std::partial_sum(f,f+257,f);
        back.resize(s.v.size());
        for(auto&r:t.runs){
            int l=r.source;
            do{
                int j=f[r.symbol]++;auto&b=s.v[j];
                assert(b.l==l);
                back[j]=int(spans.size());spans.push_back({b.l,0});
                l+=b.w;
            }while(l<r.source+r.len);
            assert(l==r.source+r.len);
        }
        assert(spans.size()==back.size());
        spans.push_back({n,0});
    }
    bool many(int d)const{return d < -n;}
    int base(int d)const{assert(many(d));return -d-n-1;}
    int more(size_t i)const{return -int(i)-n-1;}
    bool covers(int id,int l,int h)const{
        auto&a=gates[id].a;return a.lo<=l&&h<=a.hi;
    }
    void leaf(int at,int l,int h,int id){
        int d=page[at];auto&a=gates[id].a;
        if(d==0){
            page[at]=covers(id,l,h)?id:-id;c.slots++;return;
        }
        assert(d<0);
        if(!many(d)){
            int q=words.size();words.resize(q+h-l);c.built++;
            auto&b=gates[-d].a;
            std::fill(words.begin()+q+max(0,b.lo-l),words.begin()+q+min(h,b.hi)-l,-d);
            c.written+=min(h,b.hi)-max(l,b.lo);page[at]=d=more(q);
        }
        int q=base(d);
        int i=q+max(l,a.lo)-l,j=q+min(h,a.hi)-l;
        assert(i<j);for(;i!=j;i++){assert(!words[i]);words[i]=id;c.written++;}
    }
    void distribute(int b,int l,int h,int id){
        auto&a=gates[id].a;
        int p=(max(l,a.lo)-l)/K;
        while(l+K*p<min(h,a.hi)){leaf(b+p,l+K*p,min(l+K*p+K,h),id);p++;c.cells++;}
    }
    void mark(int i,int id){
        int l=spans[i].lo,h=spans[i+1].lo;
        int&d=spans[i].code;
        c.parts++;
        if(!d){
            if(covers(id,l,h)){d=id;c.full++;}
            else{d=-id;c.partial++;}
            return;
        }
        assert(d<0);
        if(!many(d)){
            int b=page.size();page.resize(b+(h-l+K-1)/K);
            c.refined++;c.cover+=h-l;
            distribute(b,l,h,-d);d=more(b);
        }
        distribute(base(d),l,h,id);
    }
    int publish(const Gate&g){
        int i=g.via;
        assert(i>=0&&g.last>=0&&g.a.lo<spans[i+1].lo&&spans[i].lo<g.a.hi);
        int id=gates.size();assert(id<=n);gates.push_back(g);
        mark(i,id);
        for(int j=i;g.a.lo<spans[j].lo;)mark(--j,id);
        for(int j=i;spans[j+1].lo<g.a.hi;)mark(++j,id);
        return id;
    }
    int get(int i,int x,bool wide,bool copied){
        assert(i>=0&&spans[i].lo<=x&&x<spans[i+1].lo);
        c.ask++;c.raw+=!copied;
        int d=spans[i].code;
        if(d>=0){
            c.fresh+=d==0;c.freshwide+=wide&&d==0;c.fast+=d>0;c.fastwide+=wide;
            c.rawhit+=d>0&&!copied;
            return d;
        }
        int p=x-spans[i].lo;
        if(many(d)){
            d=page[base(d)+p/K];c.indirect++;
            if(d>=0){c.zoom++;return d;}
            if(many(d)){c.slot++;return words[base(d)+p%K];}
            c.local++;
        }
        bool hit=covers(-d,x,x+1);c.test++;c.checked+=hit;
        return hit?-d:0;
    }
    void finish(){
        c.pages=page.size();c.terms=words.size();
        assert(c.written<=c.terms&&c.terms<=c.cover&&c.cover<=n);
        assert(c.parts<=long(spans.size()+gates.size())-3||gates.size()==1);
    }
};
}
