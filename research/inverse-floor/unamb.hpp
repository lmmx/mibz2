#pragma once
#include "payload.hpp"
#include <numeric>
namespace unamb {
using namespace payload;
struct Answer{
    // First two positions depart from a common context.
    // In the second case move a former departure to the end.
    u a=inf,b=inf;
    bool last=false;
    bool unique()const{return a==inf;}
};
struct Scan{
    const Bytes &text;
    const V<u> &sa;
    V<u> lcp,inv;
    u n,edge=inf,anchor=inf,maximum=0;
    Scan(const Bytes&t,const V<u>&r):text(t),sa(r),n(t.size()){
        assert(n&&n==r.size());
        inv.resize(n);lcp.resize(n+1);
        for(u x=0;x<n;x++)inv[sa[x]]=x;
        // Kasai on primitive rotations.
        for(u i=0,h=0;i<n;i++){
            u a=inv[i];assert(sa[a]==i);
            if(!a){h=0;continue;}
            u j=sa[a-1];
            while(h<n&&t[(i+h)%n]==t[(j+h)%n])h++;
            assert(h<n&&t[(i+h)%n]>t[(j+h)%n]);
            maximum=std::max(maximum,h);lcp[a]=h;
            if(h)--h;
        }
        for(u x=0;x<n;x++){
            u len=1+std::max(lcp[x],lcp[x+1]);
            if(len<edge){edge=len;anchor=sa[x];}
        }
    }
    bool free(u at,u d)const{
        u k=inv[at];return std::max(lcp[k],lcp[k+1])<=d;
    }
};
struct Graph{
    u n=0,d=0,cut=0,m=0;
    V<u> at,begin,end,stack;
    Bytes label,many;
    // t=n-1 is the chosen unique terminal edge. at[t] is the
    // d-gram vertex. label[t] is the next letter after the d-gram.
    void prepare(const Scan&s,u len,u final){
        d=len;n=s.n;assert(d<n&&s.free(final,d));
        cut=(final+1)%n;
        at.resize(n);label.resize(n);m=0;
        u z=(cut+d)%n,k=n-z;
        std::copy(s.text.begin()+z,s.text.end(),label.begin());
        std::copy_n(s.text.begin(),z,label.begin()+k);
        for(u j=0;j<n;j++){
            if(!j||s.lcp[j]<d)m++;
            u t=s.sa[j];if(t<cut)t+=n;
            at[t-cut]=m-1;
        }
        begin.assign(m,inf);end.resize(m);
        for(u i=0;i<n;i++){
            u v=at[i];
            begin[v]=std::min(begin[v],i);end[v]=i;
        }
    }
    // A first conflict supplies the exact two exits. A span
    // conflict suffices to decide and need not itself be the
    // vertex whose alternate last exit works.
    Answer spans(){
        many.resize(m);stack.clear();
        for(u v=0;v<m;v++)many[v]=label[begin[v]]!=label[end[v]];
        for(u t=0;t<n;t++){
            u v=at[t],e=end[v],a=begin[v];
            if(t!=e&&label[t]!=label[a])return {a,t,false};
            if(!stack.empty()&&t==stack.back())stack.pop_back();
            if(!stack.empty()&&e>stack.back())return {t,stack.back(),true};
            if(t==a&&many[v])stack.push_back(e);
        }
        assert(stack.empty());return {};
    }
    // Independent last-exit test by actual tree ancestry.
    Answer tree(){
        V<u> first(m,inf),next(m,inf),in(m),out(m);
        u root=at.back();
        for(u v=0;v<m;v++)if(v!=root){
            u p=at[end[v]+1];
            assert(end[p]>end[v]);next[v]=first[p];first[p]=v;
        }
        stack.clear();stack.push_back(root);u tick=0;
        while(!stack.empty()){
            u v=stack.back();stack.pop_back();
            if(v>=m){out[v-m]=tick;continue;}
            stack.push_back(v+m);in[v]=tick++;
            for(u p=first[v];p!=inf;p=next[p])stack.push_back(p);
        }
        assert(tick==m);
        Answer swap,change;
        for(u t=0;t<n;t++){
            u v=at[t];if(t==end[v])continue;
            if(label[t]!=label[begin[v]])swap={begin[v],t,false};
            u w=at[t+1];
            if(v!=root&&label[t]!=label[end[v]]&&(in[w]<in[v]||in[w]>=out[v]))
                change={t,end[v],true};
        }
        return swap.unique()?change:swap;
    }
    // New word expressed by the order of old edges. Supply the
    // root separately. Its final edge returns to the initial tail.
    V<u> alternate(const Answer&x)const{
        assert(!x.unique()&&at[x.a]==at[x.b]&&x.a<x.b&&x.b+1<n);
        assert(label[x.a]!=label[x.b]&&x.last==(x.b==end[at[x.a]]));
        V<u> cursor(m,inf),next(n),order(n);
        for(u t=n;t;){t--;next[t]=cursor[at[t]];cursor[at[t]]=t;}
        u v=at[0];
        for(u k=0;k<n;k++){
            u t=cursor[v];assert(t<n);cursor[v]=next[t];
            u e=t==x.a?x.b:t==x.b?x.a:t;
            order[k]=(e+cut)%n;
            if(e+1==n){assert(k+1==n);v=at[0];}
            else v=at[e+1];
        }
        assert(v==at[0]&&std::ranges::all_of(cursor,[](u a){return a==inf;}));
        return order;
    }
};
}
