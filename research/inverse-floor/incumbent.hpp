#pragma once
#include "phase.hpp"
namespace residence{
struct Promise {
    V<u> row,next,first,last,from,best;
    Bytes kept,hit,cost;
    u n=0;
    struct Result{u a=0,b=0,k=0,work=0,base=0,target=0,changes=0,stops=0;wide hash=0;};
    void init(const Phase&p,u div,bool two){
        n=p.rank.size();kept.assign(n,0);row.resize(n);
        u prior=n;
        for(u j=n;j--;){
            row[j]=p.rank[j]>>4;
            if(!j||prior-j==3||(div&&p.rank[j]*div<n&&(!two||prior-j==2))){
                kept[j]=1;prior=j;
            }
        }
    }
    void setup(){
        cost.assign(n,4);next.resize(n+1);last.assign(std::max((n+15)/16,7u),0);first.clear();
        for(u i=n;i;i--){
            u line=row[i-1];next[i]=last[line];
            if(kept[i-1])last[line]=i;
        }
        for(u i=1;i<=n;i++)if(kept[i-1]&&last[row[i-1]]==i)first.push_back(i);
    }
    u add(u cap,u delta,u&base){
        hit.assign(n+1,0);Deadlines d(n);
        for(u j=0;j<std::min(cap,u(first.size()));j++)d.add(first[j]);
        u missed=0;
        for(u i=1;i<=n;i++)if(kept[i-1]){
            if(d.has(i)){hit[i]=1;d.erase(i);}
            else missed++;
            u j=next[i];
            if(j&&cap){
                if(d.size<cap)d.add(j);
                else if(d.last()>j){d.erase(d.last());d.add(j);}
            }
        }
        assert(!d.size);
        for(u i=1;i<=n;i++)if(!hit[i]){
            if(!hit[next[i]])cost[i-1]+=delta;
            else if(kept[i-1])base+=delta;
        }
        return missed;
    }
    Result quote(u ca=512,u cb=4096){
        Result z;setup();
        z.a=add(ca,8,z.base);z.b=add(cb,24,z.base);
        u bound=z.base,prev=0;
        for(u i=0;i<n;i++)if(kept[i]){
            assert(i-prev<3);
            prev=i+1;z.k++;bound+=cost[i];z.hash=z.hash*509+i+1;
            if(!i||!kept[i-1])z.stops++;
        }
        assert(n-prev<3);
        z.work=4*z.k+8*z.a+24*z.b;
        assert(z.work==bound);
        return z;
    }
    void advance(Result&z){
        from.resize(n+2);best.resize(n+2);best[0]=0;
        for(u i=1;i<=n+1;i++){
            u first=i>3?i-3:0;
            u m=first;
            for(u j=first+1;j<i;j++)if(best[j]<best[m])m=j;
            best[i]=best[m]+(i>n?0:cost[i-1]);from[i]=m;
        }
        z.target=z.base+best[n+1];
        assert(z.target<=z.work);
        z.changes=z.k;
        for(u i=from[n+1];i;i=from[i]){
            if(!kept[i-1])z.changes++;else z.changes--;
            kept[i-1]=2;
        }
        for(auto&v:kept)v=(v==2);
    }
    void independent(const Result&z,Paths&p)const{
        auto&c=p.kept;c.lines=(n+15)/16;
        c.rows.clear();c.n=c.offers=0;
        for(u i=0;i<n;i++)if(kept[i])c.see(row[i],true);
        assert(c.n==z.k&&p.optimal(c,512)==z.a&&p.optimal(c,4096)==z.b);
    }
};
}
