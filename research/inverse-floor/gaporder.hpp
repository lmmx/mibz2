#pragma once
#include "unamb.hpp"
namespace gaporder{
using namespace unamb;
struct Switch{
    u i=inf,j=inf,level=0;
    bool exists()const{return i!=inf;}
    u height()const{return exists()?level+2:1;}
    bool near()const{return exists()&&(i+1==j||j+1==i);}
};
struct Arc{u lo,hi,gap,level;};
struct Search{
    V<Arc> open,stack;
    Switch near,far;
    u permitted=0;
    Switch cross(u d){
        stack.clear();
        for(auto&w:open)if(w.level>=d){
            while(!stack.empty()&&stack.back().hi<=w.lo)stack.pop_back();
            if(!stack.empty()&&stack.back().hi<w.hi){
                auto&x=stack.back();
                assert(x.lo<w.lo&&w.lo<x.hi&&x.hi<w.hi);
                return {x.gap,w.gap,std::min(x.level,w.level)};
            }
            stack.push_back(w);
        }
        return {};
    }
    Switch run(const Scan&s,const Bytes&l){
        open.clear();near={};far={};permitted=0;u n=s.n;
        // At most two open at each time. Process the longer first.
        for(u t=0;t<n;t++){
            u x=s.inv[t],p=open.size();
            for(u z=0;z<2;z++){
                u y=z?x+1:x-1;if(y>=n||l[x]==l[y]||t>=s.sa[y])continue;
                open.push_back({t,s.sa[y],std::min(x,y),s.lcp[std::max(x,y)]});
            }
            if(open.size()==p+2&&open[p].hi<open[p+1].hi)std::swap(open[p],open[p+1]);
        }
        for(u i=0;i+2<n;i++)if(l[i]!=l[i+2]){
            u a=s.sa[i],b=s.sa[i+1],c=s.sa[i+2];
            bool up=(b+n-a)%n<(c+n-a)%n;
            u x=i+u(up),y=i+u(!up);
            if(l[x]==l[x+1])continue;
            permitted++;
            u d=std::min(s.lcp[i+1],s.lcp[i+2]);
            if(!near.exists()||d>near.level)near={x,y,d};
        }
        int lo=-1,hi=s.maximum+1;
        while(lo+1<hi){
            u mid=(hi+lo)/2;
            auto w=cross(mid);
            if(w.exists()){far=w;lo=w.level;}
            else hi=mid;
        }
        return near.height()>=far.height()?near:far;
    }
};
struct Changed{
    Bytes l,raw;
    V<u> psi,order;
    u distance=0,letters=0,runs=0,same=0,width=0,edits=0;
    void replay(const Scan&s,const Bytes&old,u p,const Switch&w){
        distance=letters=runs=same=width=edits=0;
        if(!w.exists())return;
        u n=s.n;l=old;
        for(u i:{w.i,w.j}){
            assert(s.lcp[i+1]>=w.level&&l[i]!=l[i+1]);
            std::swap(l[i],l[i+1]);
        }
        std::array<u,256> freq{};
        for(u j=0;j<n;j++){
            freq[l[j]]++;
            distance+=l[j]!=old[j];
            if(j)runs+=((l[j-1]!=l[j])!=(old[j-1]!=old[j]));
        }
        assert(distance>=2&&distance<=4);
        same=!runs;
        std::exclusive_scan(freq.begin(),freq.end(),freq.begin(),0u);
        psi.resize(n);order.resize(n);
        for(u j=0;j<n;j++)psi[freq[l[j]]++]=j;
        u x=p;raw.resize(n);
        for(u j=0;j<n;j++){
            assert(!j||x!=p);order[x]=j;x=psi[x];raw[j]=l[x];letters+=raw[j]!=s.text[j];
        }
        assert(x==p&&letters);
        // Check shifted d-prefix group at every old rank.
        u m=0;V<u> g(n);
        for(u j=0;j<n;j++){
            if(!j||s.lcp[j]<w.level)m++;
            g[j]=m;
        }
        for(u j=0;j<n;j++){
            u y=s.sa[j],z=s.inv[(y+1)%n];
            assert(l[psi[j]]==s.text[y]&&g[psi[j]]==g[z]);
        }
    }
    void mtf(const Block&z,Bytes&data){
        if(!same)return;
        auto h=z.used;V<u> v;
        for(auto&r:z.runs){
            u rank=h.rank(l[r.x]),n=r.w;
            if(rank){v.push_back(rank+1);n--;}
            while(n){n--;v.push_back(n&1);n>>=1;}
        }
        v.push_back(z.used.n+1);
        if(v.size()!=z.symbol.size())return;
        for(u i=0;i<v.size();i++){
            auto&book=z.book(i);
            if(book.len[v[i]]!=book.len[z.symbol[i]])return;
        }
        width=1;
        for(u i=0;i<v.size();i++)edits+=v[i]!=z.symbol[i];
        assert(edits);
        z.encode(data,v);
        payload::Cursor c{data,z.start};assert(c.marker());
        Block t;t.parse(c);
        assert(t.bits==z.bits&&t.end==z.end&&t.l==l&&t.symbol==v);
    }
};
}
