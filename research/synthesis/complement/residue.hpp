#pragma once
#include "../calls/forward.hpp"
namespace rest {
using namespace calls;
struct Purchase {int k,at,w,child;};
struct Cell {
    int base=0,n=0,head=-1,root=-1,begin=-1,nitems=0,frags=0,level=0;
};
struct Part {int left,right,n,id;}; // L order, F order, width, payload
struct Counts {
    int n=0,leaves=0,narrow=0,small=0,mass=0,root=0,depth=0,inner=0,bottom=0,active=0,
        multi=0,nested=0,edge=0,whole=0,peak=0,maxpart=0,occupied=0;
    U span=0;
};
struct Residual {
    const Builder& u;
    int k;
    vector<Purchase> list;
    vector<Cell> c;
    vector<Part> parts;
    Counts q;
    int mark=-1,z=0;
    vector<Byte> selection;
    bool built(int j)const{return selection.empty()?u.width(j)>k:selection[j]!=0;}
    const Order& all()const{return u.col;}
    Residual(const Builder& b,int cut):u(b),k(cut),c(b.g.size()){}
    void head(int j){
        int tail=j;
        while(u.g[tail].next>=0)tail=u.g[tail].next;
        assert(u.width(j)>k&&c[tail].head<0);
        c[tail].head=j;
        if(!u.g[tail].count){
            assert(u.g[j].end==all().e[tail].f&&u.g[j].landing==tail);
            c[tail].root=j;++q.root;
        }
        q.span+=u.g[j].span;
    }
    void append(int j,int at,int n){
        if(!n)return;
        assert(n>0&&at+n<=c[j].n);
        parts.push_back({c[j].base+at,z,n,j});
        z+=n;
        ++c[j].frags;
        q.maxpart=std::max(q.maxpart,n);
    }
    void project(int j,int d){
        ++q.inner;
        auto& p=c[j];assert(!p.level);p.level=d;
        q.depth=std::max(q.depth,d);
        int x=0,y=0;
        for(int t=0;t<p.nitems;t++){
            auto a=list[p.begin+t];
            assert(a.at>=x);
            int gap=a.at-x;
            append(j,y,gap);
            y+=gap;
            if(a.child>=0){
                ++q.nested;
                project(a.child,d+1);
            }else ++q.bottom;
            x=a.at+a.w;
        }
        append(j,y,u.width(j)-x);
        assert(p.n==u.width(j)-x+y);
    }
    void build(){
        for(int j:u.heads)if(built(j))head(j);
        for(int j:all().L) {
            auto& p=c[j];auto& a=u.g[j];
            int w=u.width(j);
            if(!built(j)){
                ++q.leaves;q.narrow+=w;p.n=w;
            }else {
                if(a.prev<0)p.n=w;
                for(int i=0;i<a.count;++i){
                    auto h=u.children[a.begin+i];
                    assert(built(h.id));
                    int down=i+1==a.count?p.head:-1;
                    if(down>=0){
                        assert(u.g[down].end==u.g[h.id].end+h.delta&&u.width(down)==w);
                    }
                    list.push_back({h.id,h.delta,w,down});
                }
            }
        }
        // Sorting is real work. It is by the order of bookings at
        // each target, not by any future unit trajectory.
        std::sort(list.begin(),list.end(),[](Purchase a,Purchase b){
            return std::tie(a.k,a.at)<std::tie(b.k,b.at);
        });
        for(int j=0;j<int(list.size());j++){
            auto& a=list[j];auto& p=c[a.k];
            if(!p.nitems)p.begin=j;
            ++p.nitems;p.n-=a.w;
            assert(p.n>=0);
        }
        for(int j:all().L){
            auto& p=c[j];
            p.base=q.n;
            if(j==u.mark)mark=q.n;
            q.n+=p.n;
            if(built(j)&&p.n){
                q.mass+=p.n*u.g[j].span;
                ++q.active;
                q.whole+=p.n==u.width(j);
            }
        }
        // The entire F order is defined by unowned gaps in the
        // nested landing lists. No query at a narrow coordinate.
        for(int j:all().F) {
            if(!built(j))append(j,0,u.width(j));
            else if(c[j].root>=0)project(c[j].root,1);
        }
        for(int j:u.heads)if(built(j)){
            auto& p=c[j];
            assert(p.level);
            q.multi+=p.frags>1;
            q.peak=std::max(q.peak,p.frags);
            q.edge+=p.frags;
        }
        assert(z==q.n&&q.narrow+q.mass==all().n&&mark>=0);
        assert(q.nested+q.root==q.inner);
    }
    // Independent audit of both orders. mark the domain left at L,
    // induce by the actual point map and check the expanded spellings.
    void audit(){
        int n=all().n;
        vector<int> covered(n),lf(n),indices(n,-1),src(n),perm(q.n,-1);
        vector<int> origins;
        for(int j:all().L){
            auto& a=all().e[j];
            for(int r=0;r<a.w;r++){
                lf[a.l+r]=a.f+r;src[a.l+r]=j;
                if(built(j)&&u.g[j].prev>=0)covered[a.l+r]=1;
            }
            if(!built(j))continue;
            for(int t=0;t<u.g[j].count;t++){
                auto h=u.children[u.g[j].begin+t];
                for(int r=0;r<a.w;r++)assert(!covered[u.lower(h.id)+h.delta+r]++);
            }
        }
        for(int x=0;x<n;++x)if(!covered[x]){
            indices[x]=origins.size();origins.push_back(x);
        }
        assert(int(origins.size())==q.n&&origins[mark]==all().p);
        for(auto& t:parts){
            for(int i=0;i<t.n;i++){
                int x=t.left+i;
                assert(perm[x]<0&&src[origins[x]]==t.id);
                perm[x]=t.right+i;
            }
        }
        vector<vector<int>> bank(u.g.size());
        for(int j:u.heads)if(built(j)){
            auto& v=bank[j];
            for(int a=j;a>=0;a=u.g[a].next){
                v.push_back(a);
                for(int r=0;r<u.g[a].count;r++){
                    auto& p=bank[u.children[u.g[a].begin+r].id];
                    v.insert(v.end(),p.begin(),p.end());
                }
            }
            assert(int(v.size())==u.g[j].span);
        }
        int y=mark,real=all().p;
        for(int i=0;i<q.n;i++) {
            assert(real==origins[y]);
            int j=src[real];
            auto step=[&](int k){
                assert(src[real]==k);real=lf[real];
            };
            if(!built(j))step(j);
            else for(int id:bank[j])step(id);
            y=perm[y];assert(indices[real]==y);
            assert((y==mark)==(i+1==q.n));
        }
    }
};
}
