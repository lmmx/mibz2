#pragma once
#include "../diagonal/test.hpp"
namespace groups {
using namespace diag;
struct Piece {
    int start,end,group;
};
struct Cell {
    int first,last,left,w,a; // in piece list, then F start and width
    int next=-1,mass=0,target=-1;
};
struct Plan {
    vector<Piece> chunks;
    vector<Cell> g;
    vector<int> order;
    int n=0,mark=0,mass=0;
    void load(const Column& c,int price){
        n=c.n;mark=c.primary;
        int nr=c.runs.size();
        vector<int> take(nr),parent(nr);
        if(price<0){
            for(int i=0;i<nr;i++)take[i]=c.runs[i].len>-price;
        }else{
            struct Finish {int score=-99999999,id=-1;};
            std::array<Finish,256> last{};
            Finish best{0,-1};
            for(int i=0;i<nr;i++){
                auto x=c.runs[i];auto& z=last[x.symbol];
                if(z.score<best.score-price)z={best.score-price,best.id};
                parent[i]=z.id;
                z.id=i;z.score+=x.len;
                if(z.score>best.score)best=z;
            }
            for(int j=best.id;j>=0;j=parent[j])take[j]=1;
        }
        auto f=counts(c);
        std::array<int,257> aux{};
        for(int i=0;i<nr;i++){
            auto x=c.runs[i];int a=x.symbol,l=x.source,w=x.len;
            if(take[i]){
                // Omit just the primary step on the actual letter.
                auto emit=[&](int s,int k){
                    if(!k)return;
                    if(g.empty()||g.back().a!=a||g.back().left+g.back().w!=f[a]+s||price<0){
                        ++aux[a+1];int t=chunks.size();g.push_back({t,t,f[a]+s,0,a});
                    }
                    auto& y=g.back();++y.last;y.w+=k;
                    chunks.push_back({l+s,l+s+k,int(g.size())-1});mass+=k;
                };
                if(l<=mark&&mark<l+w){emit(0,mark-l);emit(mark+1-l,l+w-1-mark);}
                else emit(0,w);
            }
            f[a]+=w;
        }
        std::partial_sum(aux.begin(),aux.end(),aux.begin());
        order.resize(g.size());
        for(int i=0;i<int(g.size());i++)order[aux[g[i].a]++]=i;
    }
};
struct Arc {
    int u,v,first,last,x,y,k; // source ordinal and destination ordinal
};
struct Span {
    int x,k; // local source offset and width, consecutive on target
};
struct Stats {
    long long hits=0,joins=0,enter=0,extra=0;
    int pieces=0,success=0,cont=0,land=0;
    int clocks=0,plain=0,holey=0,words=0,misses=0;
    int short64=0,used=0,partial=0,mask=0,top=0;
};
struct Contacts {
    Plan& p;
    vector<Arc> e;
    vector<Span> z;
    Stats s;
    explicit Contacts(Plan& a):p(a){}
    void form(){
        int j=0,left=0;
        for(int i:p.order){
            auto& a=p.g[i];int r=a.left+a.w;
            while(j<int(p.chunks.size())){
                auto q=p.chunks[j];
                if(q.start>=r)break;
                int v=q.group,x=std::max(a.left,q.start),w=std::min(r,q.end)-x;
                if(w>0){
                    if(e.empty()||e.back().u!=i||e.back().v!=v){
                        int b=z.size();e.push_back({i,v,b,b,x-a.left,x-q.start+left,0});
                    }
                    auto& t=e.back();
                    assert(x-q.start+left==t.y+t.k);
                    z.push_back({x-a.left,w});
                    ++t.last;t.k+=w;s.hits+=w;
                }
                if(q.end>r)break;
                ++j;left+=q.end-q.start;
                if(j>=int(p.chunks.size())||p.chunks[j].group!=v)left=0;
            }
        }
        assert(e.size()<=2*p.g.size());
        s.enter=p.mass-s.hits;
    }
    void choose(int how){
        auto weight=[&](const Arc& a){
            int cost=how;
            return 1ll*a.k-1ll*cost*(a.last-a.first-1);
        };
        for(int i=0;i<int(e.size());i++){
            auto x=e[i];auto& a=p.g[x.u];
            if(weight(x)<=0)continue;
            if(a.next<0||weight(e[a.next])<weight(x)){
                a.next=i;a.mass=x.k;a.target=x.v;
            }
        }
        for(auto& a:p.g)if(a.next>=0){
            auto v=e[a.next];
            auto l=z[v.first],r=z[v.last-1];int span=r.x+r.k-l.x;
            int holes=span-v.k;
            ++s.success;s.pieces+=v.last-v.first;s.joins+=v.k;
            s.short64+=span<=64;s.mask+=holes?(span+63)/64:0;
            s.holey+=holes>0;s.plain+=!holes;s.misses+=holes;
            s.words+=(a.w+63)/64;
            s.cont+=v.k==a.w;s.land+=v.k==p.g[v.v].w;
            if(holes)s.top=std::max(s.top,span);
            // Split at empty words and long uninterrupted spans.
            int bit=-1;
            for(int j=v.first;j<v.last;j++){
                int x=z[j].x,y=x+z[j].k-1;
                if(x>bit){++s.used;bit=x+63;}
                if(y>bit){++s.used;bit=y;}
            }
        }
        s.extra=s.hits-s.joins;
    }
};
}
