#pragma once
#include "../suffix/sweep.hpp"
namespace predict {
using namespace suffix;
struct Plan {
    vector<char> take;
    int mass=0,runs=0,groups=0;
    explicit Plan(const ColumnWord& u,int cost,bool force=false,const vector<char>* barrier=nullptr){
        int r=u.runs.size();
        take.assign(r,0);
        if(cost<0){
            for(int i=0;i<r;i++)take[i]=u.runs[i].w>-cost;
        }else{
            struct Best {int z,i;};
            Best best={0,-1};
            vector<Best> last(u.size.size(),{-10000000,-1});
            vector<int> parent(r);
            int x=0,cut=-1;
            for(int i=0;i<r;i++){
                auto v=u.runs[i];
                bool marked=force&&x<=u.p&&u.p<x+v.w;
                x+=v.w;
                if(marked){cut=i;continue;}
                auto& z=last[v.a];
                if(z.i<cut||z.z<best.z-cost)z={best.z-cost,best.i};
                parent[i]=z.i;z.i=i;z.z+=v.w;
                if(z.z>best.z)best=z;
                if(barrier&&(*barrier)[i])cut=i;
            }
            for(int i=best.i;i>=0;i=parent[i])take[i]=1;
        }
        int c=-1;
        for(int i=0;i<r;i++)if(take[i]){
            auto v=u.runs[i];
            groups+=v.a!=c;c=v.a;++runs;mass+=v.w;
        }
    }
};
struct Geometry {
    int thin=0,retained=0,voids=0,holes=0,both=0;
    int ports=0,enters=0,exits=0;
    int active=0,nl=0,nf=0,nlf=0;
    int primary=0;
    struct Code {int a,k;};
    vector<Code> changed;
    void run(const ColumnWord& u,const Plan& v){
        int r=u.runs.size(),d=u.size.size();
        vector<int> pos(d+1),order(r),l(d),f(d);
        for(auto x:u.runs)++pos[x.a+1];
        std::partial_sum(pos.begin(),pos.end(),pos.begin());
        for(int i=0;i<r;i++)order[pos[u.runs[i].a]++]=i;
        int last=-1,left=-2,right=-2,ends=-1;
        int i=0,j=0,p=0,q=0,x=0;
        while(i<r){
            int h=order[j];
            auto a=u.runs[i],b=u.runs[h];
            int k=std::min(a.w-p,b.w-q);
            bool up=v.take[i],dn=v.take[h];
            if(x<=u.p&&u.p<x+k)primary=up;
            if(!up){
                retained+=k;
                if(!p){++thin;voids+=last!=0;}
            }
            if(up&&!p&&last==0&&ends==a.a)++holes;
            last=up;
            if(up)ends=a.a;
            if(!up&&!dn){both+=k;}
            else{
                int head=up?a.a:-1,tail=dn?b.a:-1;
                if(head!=left){
                    if(head<0)++enters;
                    else{
                        changed.push_back({head,l[head]});++nl;
                    }
                }
                if(tail!=right){
                    if(tail<0)++exits;
                    else ++nf;
                }
                if(up)l[head]+=k;
                if(dn)f[tail]+=k;
                if(!up)ports+=k;
                left=head;right=tail;
                active+=k;
            }
            if((p+=k)==a.w){++i;p=0;}
            if((q+=k)==b.w){++j;q=0;}
            x+=k;
        }
        // Count breaks in the two orders of the same internal
        // occurrences. The second sweep reads only for this audit.
        vector<int> start(d+1),index(nl);
        for(auto e:changed)++start[e.a+1];
        std::partial_sum(start.begin(),start.end(),start.begin());
        for(auto e:changed)index[start[e.a]++]=e.k;
        int g=0,cur=-1;
        i=j=p=q=0;right=-2;
        int prev=-1,nh=0;
        while(i<r){
            int h=order[j];
            auto a=u.runs[i],b=u.runs[h];
            int k=std::min(a.w-p,b.w-q);
            bool up=v.take[i],dn=v.take[h];
            if(!up&&!dn){}
            else{
                if(dn){
                    int c=b.a;
                    if(c!=cur){
                        cur=c;prev=0;
                        g=c?start[c-1]:0;
                    }
                    if(right!=c&&!(g<start[c]&&index[g]==prev))++nh;
                    prev+=k;
                    while(g<start[c]&&index[g]<prev)++g;
                    right=c;
                }else right=-1;
            }
            if((p+=k)==a.w){++i;p=0;}
            if((q+=k)==b.w){++j;q=0;}
        }
        nlf=nl+nh;
        assert(x==u.n&&f==l&&retained==u.n-v.mass&&active==u.n-both&&ports==retained-both);
    }
};
}
