#pragma once
#include "marginal.hpp"
#include "../turns/invert.hpp"
namespace grove {
// t uses increasing postorder identifiers after trimming. A path
// through the heaviest subtrees becomes one composite insertion list.
struct Contract {
    const Router& t;
    Router c;
    vector<int> heavy,names,owner,head,depth,seen,path;
    turns::Measures bill;
    turns::Invert op;
    int height=0,longest=0,parts=0,forms=0;
    explicit Contract(const Router& v):t(v),op(bill){}
    turns::Edits chain(int l,int r){
        if(l+1<r){
            int m=(l+r)/2;
            auto a=chain(l,m);auto b=chain(m,r);
            return op.merge(a,b);
        }
        int p=path[l],x=0;
        auto row=t.v[p];
        turns::Edits edits;
        for(int i=row.first;i<row.last;i++){
            auto e=t.e[i];
            if(e.a<0||e.a!=heavy[p])
                edits.push_back({x,e.w,e.a<0?e.a:owner[e.a]});
            else x+=e.w;
        }
        parts+=edits.size();
        return edits;
    }
    void run(int sigma,int minpath=2){
        int m=t.v.size();
        if(!m){c.root=t.root;return;}
        heavy.assign(m,-1);names.resize(m);owner.assign(m,-1);
        seen.assign(m+sigma,-1);head.assign(m,1);depth.assign(m,0);
        // Count the leaf reached directly as well as nonleaf children.
        for(int j=0;j<m;j++){
            int top=0;
            auto v=t.v[j];
            for(int i=v.first;i<v.last;i++){
                auto x=t.e[i];
                if(x.a<0){
                    int h=m+(~x.a);
                    if(seen[h]!=j){++names[j];seen[h]=j;}
                    continue;
                }
                int a=x.a;assert(a<j);
                if(seen[a]==j)continue;
                seen[a]=j;names[j]+=names[a];
                if(names[a]>top){top=names[a];heavy[j]=a;}
            }
            if(heavy[j]>=0)head[heavy[j]]=0;
        }
        assert(names[t.root]==sigma);
        vector<int> length(m);
        for(int j=0;j<m;j++)length[j]=1+(heavy[j]<0?0:length[heavy[j]]);
        if(minpath>2)for(int j=m-1;j>=0;j--)if(head[j]&&length[j]<minpath&&heavy[j]>=0){
            head[heavy[j]]=1;heavy[j]=-1;
        }
        for(int j=0;j<m;j++)if(head[j])owner[j]=c.fresh();
        for(int j=0;j<m;j++)if(head[j]){
            int id=owner[j];c.begin(id);
            path.clear();
            for(int a=j;a>=0;a=heavy[a])path.push_back(a);
            longest=std::max(longest,int(path.size()));
            if(path.size()==1){
                auto row=t.v[j];
                for(int i=row.first;i<row.last;i++){
                    auto e=t.e[i];
                    assert(e.a<0||head[e.a]);
                    c.add(id,e.a<0?e.a:owner[e.a],e.w);
                }
            }else{
                ++forms;
                auto y=chain(0,path.size());
                for(auto e:y){assert(!e.k);c.add(id,e.a,e.w);}
            }
            auto z=c.v[id];
            int d=0;
            for(int i=z.first;i<z.last;i++){
                int x=c.e[i].a;
                if(x>=0){assert(x<id);d=std::max(d,depth[x]);}
            }
            depth[id]=d+1;
        }
        c.root=owner[t.root];height=depth[c.root];
    }
};
}
