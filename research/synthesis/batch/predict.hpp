#pragma once
#include "chain.hpp"
namespace batch {
// Counts joins from the final gap paths. Every endpoint of a new
// group is introduced before any arrow in that group.
inline int predict(int n,const Groups& t){
    int r=t.order.size();
    vector<int> begin(n,r),end(n,r),edge(n,-1),back(n,-1),next(n,-1),prev(n,-1);
    for(int j=0;j<r;j++){
        auto e=t.order[j];
        for(int x:{e.l,e.l+e.w})if(x&&x<n)begin[x]=std::min(begin[x],t.when[j]);
        for(int x:{e.f,e.f+e.w})if(x&&x<n)end[x]=std::min(end[x],t.when[j]);
        for(int i=1;i<e.w;i++){
            int a=e.f+i,c=e.l+i;
            assert(edge[a]<0&&back[c]<0);
            edge[a]=back[c]=j;next[a]=c;prev[c]=a;
        }
    }
    int seen=0,price=r;
    for(int x=1;x<n;x++)if(back[x]<0){
        int y=x,z=begin[x],best=-1,o=n,l=0,d=0; ++seen;
        for(;edge[y]>=0;y=next[y]){
            int j=edge[y],i=y-t.order[j].f;++seen;
            if(j>best||(j==best&&i<o)){best=j;o=i;l+=j>=z;}
        }
        int p=best;
        z=end[y];best=-1;o=n;
        for(;prev[y]>=0;){
            y=prev[y];int j=edge[y],i=y-t.order[j].f;
            if(j>best||(j==best&&i<o)){best=j;o=i;d+=j>=z;}
        }
        assert(y==x&&p==best);
        price+=l+d-(l&&d);
    }
    assert(seen==n-1);return price;
}
inline void compare(int n,const Groups& t,const Chain& h,int count){
    vector<Wire> w(t.order.begin(),t.order.begin()+count);
    std::sort(w.begin(),w.end(),[](Wire a,Wire b){return a.l<b.l;});
    Bands p(n,w);bool ok=p.run();assert(ok);audit(p);
    auto get=[](const Book& b,const vector<Vertex>& z){
        std::map<int,std::tuple<int,int,Bytes>> m;
        for(auto u:z)if(u.w){
            Bytes t;if(u.word)b.spell(u.word,t);m[u.l]={u.f,u.w,t};
        }
        return m;
    };
    assert(get(h.book,h.table(true))==get(p.book,p.v));
}
}
