#pragma once
#include "cut.hpp"
namespace predict {
struct Overlap {
    struct Atom {int run,l,f,w;};
    vector<Atom> m;
    vector<Transit::Arc> a;
    vector<int> self;
    int price,tax,hits=0;
    // No full order of run numbers or per-row links. Restrict both
    // orders to eligible widths, then merge only those intervals.
    Overlap(const ColumnWord& u,int threshold,int toll):price(threshold),tax(toll){
        int d=u.size.size(),r=u.runs.size(),x=0;
        vector<int> cursor(d+1),count(d+1);
        std::partial_sum(u.size.begin(),u.size.end(),cursor.begin()+1);
        for(int i=0;i<r;i++){
            auto z=u.runs[i];
            if(z.w*(1+tax)>price){
                m.push_back({i,x,cursor[z.a],z.w});
                ++count[z.a+1];
            }
            cursor[z.a]+=z.w;x+=z.w;
        }
        vector<int> order(m.size());
        self.resize(m.size());
        std::partial_sum(count.begin(),count.end(),count.begin());
        int C=m.size();
        for(int i=0;i<C;i++)order[count[u.runs[m[i].run].a]++]=i;
        int i=0,j=0;
        while(i<C&&j<C){
            int h=order[j];
            auto p=m[i],q=m[h];
            int r=p.l+p.w,s=q.f+q.w;
            int k=std::min(r,s)-std::max(p.l,q.f);
            if(k>0){
                if(h==i)self[i]=k;
                else a.push_back({h,i,k});
            }
            i+=r<=s;j+=s<=r;++hits;
        }
    }
    struct Mark {
        vector<char> y;
        int port=0,spent=0,num=0,fee=0,base=0,add=0,remove=0;
    };
    Mark measure(vector<char> v,int n)const{
        Mark z;z.y=std::move(v);z.spent=n;
        for(int i=0;i<int(m.size());i++){
            auto w=m[i].w;
            bool on=w>price;
            z.add+=z.y[i]&&!on;z.remove+=on&&!z.y[i];
            if(z.y[i]){
                ++z.num;z.spent-=w;z.port+=w-self[i];
            }
        }
        for(auto e:a)if(z.y[e.src]&&z.y[e.dst])z.port-=e.w;
        z.fee=z.spent+price*z.num+tax*z.port;
        return z;
    }
    vector<int> changes(const vector<char>& v)const{
        vector<int> g(v.size());
        for(int i=0;i<int(v.size());i++)
            g[i]=m[i].w-price-tax*(m[i].w-self[i]);
        for(auto e:a){
            g[e.src]+=tax*e.w*v[e.dst];
            g[e.dst]+=tax*e.w*v[e.src];
        }
        return g;
    }
    vector<Mark> local(int n)const{
        int k=m.size();
        vector<char> mask;
        for(auto v:m)mask.push_back(v.w>price);
        vector<Mark> out;
        out.push_back(measure(mask,n));
        auto g=changes(mask);
        vector<char> h=mask;
        for(int i=0;i<k;i++)if(g[i]>0)h[i]=1;
        out.push_back(measure(h,n));
        for(int i=0;i<k;i++)if(g[i]<0)h[i]=0;
        out.push_back(measure(h,n)); // no monotonicity guarantee
        h=out[1].y;
        g=changes(h);
        for(int i=0;i<k;i++)if(g[i]<0)h[i]=0;
        out.push_back(measure(h,n));
        // Exhaust all additions, then all removals. This diagnostic
        // uses a complete scan at every wave to test the limit.
        h=mask;
        for(bool up:{true,false})for(;;){
            g=changes(h);
            int f=0;
            for(int i=0;i<k;i++)if(h[i]!=up&&(up?g[i]>0:g[i]<0)){h[i]=up;++f;}
            if(!f)break;
        }
        out.push_back(measure(h,n));
        g=changes(h);
        for(int i=0;i<k;i++)assert(h[i]?g[i]>=0:g[i]<=0);
        assert(out[1].fee<=out[0].fee&&out[3].fee<=out[1].fee);
        assert(out[4].fee<=out[0].fee);
        return out;
    }
};
}
