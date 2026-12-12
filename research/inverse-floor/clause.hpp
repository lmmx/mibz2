#pragma once
#include "minor.hpp"
#include <cmath>
#include <set>
struct Clause:Minor{
    using Wide=std::uint64_t;
    void init(const char*file,u t,u budget){
        std::ifstream src(file,std::ios::binary);Graph b;
        for(u j=0;j<431;j++)for(u k=0;k<3;k++){
            u i,m;read(src,i);read(src,m);assert(j==i&&k==m);
            vec(src,b.a);vec(src,b.e);if(m==t||t==3)append(b);
        }
        assert(src.peek()==-1);
        index();build(budget);
    }
    struct Verdict{
        u height=0,orders=0,extra=0,uses=0,largest=0;
        V<u> mask,t;
    };
    Verdict settle(const V<Byte>&allow)const{
        V<u> choice(k);
        for(u j=0;j<cells.size();j++)choice[cells[j].original]=allow[j];
        // Whole graph, even if the projection has thrown rows away.
        Verdict v;v.mask.assign(k,0);v.t.assign(a.size(),1);
        V<u> counts(32*k),sum(k),mx(k);
        for(u s=0;s<order.size();){
            u c=ids[order[s]],end=s;
            u common=1;
            while(end<order.size()&&ids[order[end]]==c){common=std::max(common,v.t[order[end]]);end++;}
            v.height=std::max(v.height,common);assert(common<32);
            for(u q=s;q<end;q++){
                u x=order[q];
                if(!choice[c])v.t[x]=common;
                u h=v.t[x];v.mask[c]|=1u<<h;
                sum[c]++;mx[c]=std::max(mx[c],++counts[c*32+h]);
                for(u j=first[x];j<first[x+1];j++){
                    u y=by[j];v.t[y]=std::max(v.t[y],h+1);
                }
            }
            s=end;
        }
        for(auto [i,j]:e)assert(v.t[i]<v.t[j]);
        for(u c=0;c<k;c++){
            u n=std::popcount(v.mask[c]);
            if(n>1){v.orders++;assert(choice[c]);}
            v.extra+=n-1;v.uses+=sum[c]-mx[c];v.largest=std::max(v.largest,n);
        }
        return v;
    }
    // Count all sequences of exactly limit genuine edges with an
    // optional equality between consecutive edges. Count each
    // sequence once by its genuine edges.
    Wide price(const V<Byte>&allow,V<Wide>&loss)const{
        auto n=ident.size();
        V<Wide> prefix((limit+1)*n),next(n),cur(n);
        for(auto d:edges)prefix[n+d.b]++;
        for(u h=1;h<limit;h++){
            auto before=prefix.data()+h*n;
            for(u c=0;c<cells.size();c++){
                auto r=cells[c];
                if(allow[c]||r.high==r.low+1)std::copy(before+r.low,before+r.high,cur.begin()+r.low);
                else{
                    Wide sum=std::accumulate(before+r.low,before+r.high,Wide(0));
                    std::fill(cur.begin()+r.low,cur.begin()+r.high,sum);
                }
            }
            for(auto d:edges)before[n+d.b]+=cur[d.a];
        }
        auto total=std::accumulate(prefix.begin()+n*limit,prefix.end(),Wide(0));
        loss.assign(cells.size(),0);
        if(!total)return 0;
        std::fill(cur.begin(),cur.end(),0);
        for(auto d:edges)cur[d.a]++;
        for(u h=1;h<limit;h++){
            auto before=prefix.data()+(limit-h)*n;
            for(u c=0;c<cells.size();c++){
                auto q=cells[c];
                if(allow[c]||q.high==q.low+1)continue;
                Wide sum=std::accumulate(cur.begin()+q.low,cur.begin()+q.high,Wide(0));
                for(u i=q.low;i<q.high;i++){
                    loss[c]+=before[i]*(sum-cur[i]);cur[i]=sum;
                }
                assert(loss[c]<=total);
            }
            std::fill(next.begin(),next.end(),0);
            for(auto d:edges)next[d.a]+=cur[d.b];
            cur.swap(next);
        }
        assert(std::accumulate(cur.begin(),cur.end(),Wide(0))==total);
        return total;
    }
    V<Byte> greedy(){
        V<Byte> free(cells.size());V<u> chosen;
        V<Wide> loss;
        Wide expect=~Wide(0);
        for(;;){
            Wide n=price(free,loss);
            if(expect==~Wide(0))std::cerr<<"initial paths "<<n<<'\n';
            else assert(n==expect);
            if(!n)break;
            auto it=std::max_element(loss.begin(),loss.end());
            assert(*it);
            u i=it-loss.begin();chosen.push_back(i);
            free[i]=1;expect=n-*it;
        }
        std::cerr<<"greedy "<<chosen.size()<<'\n';
        for(auto it=chosen.rbegin();it!=chosen.rend();++it){
            free[*it]=0;
            if(path(free).height>limit)free[*it]=1;
        }
        auto r=settle(free);
        assert(r.height<=limit);
        std::cerr<<"reduced "<<r.orders<<" levels "<<r.height<<" extra "<<r.extra<<" affected "<<r.uses<<" max "<<r.largest<<'\n';
        return free;
    }
    // Produce a path of least real cost through each interior key
    // and at each possible depth. A different occurrence at the key
    // costs its quoted value. An identical occurrence is free.
    struct Part{double cost;u id;};
    struct End{double cost;u edge,prior;};
    using Layer=V<End>;
    using Bank=V<Layer>;
    static constexpr double large=1e6;
    V<Part> pick(const Layer&row)const{
        V<Part> r;
        for(auto c:cells){
            auto i=std::min_element(row.begin()+c.low,row.begin()+c.high,[](auto x,auto y){return x.cost<y.cost;});
            r.push_back({i->cost,u(i-row.begin())});
        }
        return r;
    }
    Bank walk(const V<double>&v,bool backwards,u depth)const{
        Bank m(1);
        for(u h=1;h<=depth;h++){
            Layer y(ident.size(),{large,nil,nil});
            V<Part> r;
            if(h>1)r=pick(m.back());
            for(u j=0;j<edges.size();j++){
                auto d=edges[j];if(backwards)std::swap(d.a,d.b);
                u c=at[d.a];double value=0;
                u prior=d.a;
                if(h>1){
                    value=m.back()[prior].cost;
                    if(r[c].cost+v[c]<value){value=r[c].cost+v[c];prior=r[c].id;}
                }
                if(value<y[d.b].cost)y[d.b]={value,j,prior};
            }
            m.push_back(std::move(y));
        }
        return m;
    }
};
