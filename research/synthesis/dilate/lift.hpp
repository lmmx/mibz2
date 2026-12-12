#pragma once
#include "../predict/plan.hpp"
#include "../diagonal/exchange.hpp"
#include <queue>
namespace dilate {
using namespace diag;
struct Bill {
    int needed=0,paths=0,broken=0,roots=0,children=0,comp=0,probes=0;
    int extra=0,widest=0,deep=0,top=0,spans=0,paid=0,lost=0,bands=0,cuts=0;
    long long area=0;
};
struct Transfer {
    // The hole before wire at L index at, and its exit through ordinary
    // gaps to physical coordinate pos of another hole numbered dst.
    int at,h,dst=-1,pos=-1,first=0,count=0,degree=0,width=0;
    bool broken=false;
    Transfer(int i,int height):at(i),h(height),width(height){}
};
struct Slot {int base,w,skip;};
struct Lift {
    const vector<Wire>& x;
    int n,m,r;
    vector<Transfer> y;
    vector<int> node,steps,delta,extra,first,changed;
    vector<int> rank,ordered;
    vector<Slot> slots;
    Atlas g;
    Bill b;
    explicit Lift(const vector<Wire>& v,int size):x(v),n(size),m(n),r(x.size()){
        node.assign(r+1,-1);rank.resize(r+1);delta.resize(r+1);extra.resize(r);
        for(int i=0;i<=r;i++){
            int k=length(i);assert(k>=0);
            rank[i]=(i?rank[i-1]+length(i-1):0);
            if(i==r)break;
            m-=v[i].w;
            if(i&&k&&v[i].a==v[i-1].a&&v[i-1].f+v[i-1].w==v[i].f){
                node[i]=y.size();y.emplace_back(i,k);b.needed+=k;
            }
        }
        assert(m==rank[r]+length(r));
    }
    int begin(int i)const{return i?x[i-1].l+x[i-1].w:0;}
    int length(int i)const{return (i==r?n:x[i].l)-begin(i);}
    // A strict interior gap has exactly one antecedent among strict
    // gaps of one wire. No two distinct walks can share one.
    void trace(){
        for(auto& e:y){
            int p=x[e.at].f;e.first=steps.size();
            for(;;){
                // j is the number of L intervals starting strictly before p.
                int u=0,v=r;
                while(u<v){
                    int k=(u+v)/2;++b.probes;
                    if(x[k].l<p)u=k+1;else v=k;
                }
                if(p>=begin(u)){e.pos=p;e.dst=u;break;}
                int i=u-1;
                steps.push_back(i);
                p+=x[i].f-x[i].l;
                assert(int(steps.size())<=n);
            }
            e.count=int(steps.size())-e.first;
            b.top=std::max(b.top,e.count+1);
        }
        b.paths=steps.size();
    }
    void balance(){
        int d=y.size();
        auto indegrees=[&](){
            for(auto& e:y)e.degree=0;
            for(auto e:y)if(!e.broken&&node[e.dst]>=0)++y[node[e.dst]].degree;
        };
        auto peel=[&](bool pay){
            vector<int> list;
            for(int i=0;i<d;i++)if(!y[i].degree&&!y[i].broken)list.push_back(i);
            for(int i=0;i<int(list.size());i++){
                auto e=y[list[i]];
                int j=node[e.dst];
                if(j>=0){
                    if(pay)y[j].width+=e.width;
                    if(!--y[j].degree)list.push_back(j);
                }
            }
            return int(list.size());
        };
        indegrees();
        int count=peel(false);
        for(int i=0;i<d;i++)if(y[i].degree>0){
            int j=i;
            do{y[j].degree=0;++count;j=node[y[j].dst];}while(j!=i);
            node[y[i].at]=-1;y[i].broken=true;++b.broken;
        }
        assert(count==d);
        indegrees();int kept=peel(true);
        assert(kept+b.broken==d);
        first.resize(r+2);
        for(auto& e:y)if(!e.broken){
            b.extra+=e.h;b.widest=std::max(b.widest,e.width);
            b.area+=int64_t(e.count+1)*e.width;
            ++first[e.dst+1];
            if(node[e.dst]<0)++b.roots;
            else ++b.children;
            delta[e.dst]+=e.width;
            for(int i=0;i<e.count;i++)extra[steps[e.first+i]]+=e.width;
        }
        std::partial_sum(first.begin(),first.end(),first.begin());
        auto out=first;ordered.resize(kept);
        for(int j=0;j<d;j++)if(!y[j].broken)ordered[out[y[j].dst]++]=j;
        for(int i=0;i<=r;i++){
            std::sort(ordered.begin()+first[i],ordered.begin()+first[i+1],
                      [&](int a,int c){++b.comp;return y[a].pos<y[c].pos;});
            if(node[i]>=0)assert(y[node[i]].width==length(i)+delta[i]);
        }
    }
    // Emit in augmented *start* order, retaining original indices.
    // Use an explicit stack, since all bridges can form one path.
    void list(int i){
        struct Job {int id,next,l,skip;};
        vector<Job> st;
        st.push_back({i,first[i],begin(i),0});
        while(!st.empty()){
            auto& h=st.back();int site=h.id;
            int j=h.next<first[site+1]?ordered[h.next++]:-1;
            int p=j<0?begin(site)+length(site):y[j].pos;
            assert(p>=h.l);
            if(p>h.l){
                int start=rank[site]+h.l-begin(site);
                int w=p-h.l;
                if(h.skip)++b.paid;
                if(!slots.empty()&&slots.back().base+slots.back().w==start&&slots.back().skip==h.skip)
                    slots.back().w+=w;
                else slots.push_back({start,w,h.skip});
            }
            if(j<0)st.pop_back();
            else{
                h.l=p;
                auto e=y[j];int skip=h.skip+e.count+1;
                st.push_back({e.at,first[e.at],begin(e.at),skip});
                b.deep=std::max(b.deep,skip);
            }
        }
    }
    bool form(){
        if(int64_t(n)+b.area>1000000000)return false;
        int l=0;
        vector<int> through;
        for(int i=0;i<=r;i++){
            int w=length(i)+delta[i];
            if(node[i]<0){
                if(w){g.gap[0].push_back({l,w});list(i);}
                l+=w;if(i==r)break;
                g.thick.push_back({l,x[i].f,x[i].w+extra[i],x[i].a});
                through.push_back(x[i].w);
            }else{
                assert(i>0&&i<r);
                g.thick.back().w+=w+x[i].w+extra[i];l+=w;
                through.back()+=x[i].w;
            }
            l+=x[i].w+extra[i];
        }
        assert(l==n+b.area);
        g.order.resize(g.thick.size());std::iota(g.order.begin(),g.order.end(),0);
        std::sort(g.order.begin(),g.order.end(),[&](int i,int j){return g.thick[i].f<g.thick[j].f;});
        int base=0,physical=0;
        for(int i:g.order){
            auto& a=g.thick[i];
            int k=a.f-base;assert(k>=0);
            if(k>0)g.gap[1].push_back({physical,k});
            physical+=k;base=a.f+through[i];a.f=physical;physical+=a.w;
        }
        if(base<n){g.gap[1].push_back({physical,n-base});physical+=n-base;}
        assert(l==physical);g.n=l;g.ports=m;
        long long W=0;int nslots=0;
        for(auto e:slots){nslots+=e.w;W+=int64_t(e.w)*e.skip;}
        assert(W==b.area&&nslots==m);
        b.spans=slots.size();
        return true;
    }
    bool run(){trace();balance();return form();}
};
}
