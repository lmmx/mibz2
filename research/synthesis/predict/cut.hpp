#pragma once
#include "plan.hpp"
namespace predict {
struct Flow {
    struct Arc {int to,next,c;};
    vector<Arc> e;
    vector<int> head,dist,cur,q;
    int calls=0,scans=0;
    int vertex(){head.push_back(-1);return int(head.size())-1;}
    void arc(int x,int y,int c){
        if(!c||x==y)return;
        int k=e.size();e.push_back({y,head[x],c});e.push_back({x,head[y],0});
        head[x]=k;head[y]=k+1;
    }
    int send(int x,int t,int k){
        if(x==t)return k;
        int amount=0;
        for(int& j=cur[x];j>=0;j=e[j].next){
            auto& a=e[j];++scans;
            if(a.c&&dist[a.to]==dist[x]+1){
                int w=send(a.to,t,std::min(k-amount,a.c));
                a.c-=w;e[j^1].c+=w;amount+=w;
                if(amount==k)break;
            }
        }
        return amount;
    }
    int solve(int s,int t){
        int answer=0;
        while(true){
            dist.assign(head.size(),-1);dist[s]=0;
            q.clear();q.push_back(s);
            for(int i=0;i<int(q.size());i++){
                int x=q[i];
                for(int j=head[x];j>=0;j=e[j].next){
                    auto a=e[j];++scans;
                    if(a.c&&dist[a.to]<0){
                        dist[a.to]=dist[x]+1;q.push_back(a.to);
                    }
                }
            }
            if(dist[t]<0)return answer;
            cur=head;++calls;
            int d=send(s,t,1000000000);
            assert(d>0);answer+=d;
        }
    }
};
struct Transit {
    struct Arc {int src,dst,w;};
    vector<Arc> a;
    explicit Transit(const ColumnWord& u){
        int r=u.runs.size(),d=u.size.size();
        vector<int> pos(d+1),order(r);
        for(auto x:u.runs)++pos[x.a+1];
        std::partial_sum(pos.begin(),pos.end(),pos.begin());
        for(int i=0;i<r;i++)order[pos[u.runs[i].a]++]=i;
        int i=0,j=0,p=0,q=0;
        while(i<r){
            int h=order[j];
            int l=u.runs[i].w,w=u.runs[h].w;
            int k=std::min(l-p,w-q);
            // An occurrence of L in run h has its LF image in run i.
            a.push_back({h,i,k});
            if((p+=k)==l){p=0;++i;}
            if((q+=k)==w){q=0;++j;}
        }
        assert(int(a.size())<2*r);
    }
    int ports(const vector<char>& mask)const{
        int z=0;for(auto x:a)if(mask[x.src]&&!mask[x.dst])z+=x.w;return z;
    }
};
struct Solve {
    Flow g;
    vector<char> drop;
    int obj=0,pins=0,candidates=0,edges=0,open=0,steps=0,prior=0,changed=0;
    Solve(const ColumnWord& u,const Transit& t,int cost,int mu){
        int s=g.vertex(),e=g.vertex();
        int r=u.runs.size();vector<int> id(r,e);
        for(int i=0;i<r;i++){
            int w=u.runs[i].w;
            if(w*(1+mu)<=cost){pins+=w;continue;}
            int v=id[i]=g.vertex();++candidates;
            if(w>cost){g.arc(s,v,w-cost);pins+=cost;}
            else{g.arc(v,e,cost-w);pins+=w;}
        }
        if(mu)for(auto a:t.a){
            int x=id[a.src],y=id[a.dst];
            if(x==e||x==y)continue;
            g.arc(x,y,mu*a.w);++edges;
        }
        obj=pins+g.solve(s,e);
        drop.assign(r,0);int check=0;
        for(int i=0;i<r;i++){
            int w=u.runs[i].w;
            bool in=g.dist[id[i]]>=0;
            drop[i]=in;
            changed+=in!=(w>cost);
            check+=in?cost:w;
            if(in){++steps;}else prior+=w;
        }
        open=t.ports(drop);
        assert(check+mu*open==obj);
    }
};
}
