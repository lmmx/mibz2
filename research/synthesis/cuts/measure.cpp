#include "../chains/paths.hpp"
#include <iostream>
namespace cuts {
using namespace paths;
struct Level {
    vector<Edge> e;
    vector<int> order;
    int n;
    Level()=default;
    explicit Level(const Column& c):e(c.runs.size()),order(e.size()),n(c.n){
        std::array<int,257> k{};
        for(auto x:c.runs) ++k[x.symbol+1];
        std::partial_sum(k.begin(),k.end(),k.begin());
        int h=0;
        for(auto x:c.runs) {
            int i=k[x.symbol]++;
            e[i]={x.dest,x.source,x.len,1};
            order[h++]=i;
        }
    }
    bool next(Level& t, int id, int d) const {
        int r=e.size();
        vector<int> left(r),to(r,-1),at(r),len(r),spine;
        int j=0,w=0,active=0,ties=0,unary=0;
        for(int i=0;i<r;++i) {
            auto x=e[i];
            while(e[order[j]].l+e[order[j]].w<=x.f) ++j;
            left[i]=j;
            int y=order[j];
            ties+=e[y].l==x.f;
            if(x.f+x.w<=e[y].l+e[y].w) {
                to[i]=y;at[i]=x.f-e[y].l;len[i]=e[y].word; ++unary;
            } else {
                at[i]=w;w+=x.w;++active;
            }
        }
        std::cout<<id<<','<<d<<','<<n<<','<<r<<','<<ties<<','<<active<<','<<w;
        if(!active) {std::cout<<",0,0,0,0,0,0\n";return false;}
        // Resolve the translations and lengths of all unary nodes.
        // The tested large inputs are one orbit.
        int maxdepth=0;
        vector<int> depth(r);
        for(int i=0;i<r;++i) {
            for(int k=i;to[k]>=0;k=to[k]) {
                spine.push_back(k);
                assert(int(spine.size())<=r);
            }
            while(!spine.empty()) {
                int k=spine.back();spine.pop_back();
                int p=to[k];
                at[k]+=at[p];len[k]+=len[p];depth[k]=depth[p]+1;
                to[k]=-2;maxdepth=std::max(maxdepth,depth[k]);
            }
        }
        t.n=w;
        vector<Edge> newlist;
        int maxlen=0;
        long material=0,run=0,unit=0;
        for(int i=0;i<r;++i) if(to[i]==-1) {
            int s=e[i].f,b=s+e[i].w,x=at[i];
            for(int z=left[i];s<b;++z) {
                int y=order[z],a=std::min(b,e[y].l+e[y].w);
                int l=e[y].word+len[y];
                maxlen=std::max(maxlen,l);material+=l;
                newlist.push_back({at[y]+s-e[y].l,x,a-s,l});
                run+=a-s;
                unit+=a-s==1;
                x+=a-s;s=a;
            }
        }
        assert(run==w && int(newlist.size())==r-ties+active);
        std::cout<<','<<newlist.size()<<','<<material<<','<<maxlen<<','<<maxdepth<<','<<unit<<','<<unary<<'\n';
        // Dense directory orders the reference. A forest can do that too.
        t.e.clear();t.order.clear();
        vector<int> pos(w,-1);
        for(int i=0;i<int(newlist.size());++i) pos[newlist[i].f]=i;
        t.order.resize(newlist.size());
        long check=0;
        for(int h:pos)if(h>=0){
            check+=long(newlist[h].w)*newlist[h].word;
            t.order[h]=t.e.size();t.e.push_back(newlist[h]);
        }
        assert(check>0 && t.e.size()==newlist.size());
        return true;
    }
};
} // namespace cuts
int main(int argc,char**argv){
    assert(argc>=2);
    std::cout<<"block,d,n,r,ties,active,w,pieces,bank,maxlen,depth,unit,unary\n";
    for(int i=0;i<431;++i) {
        auto c=diag::read(diag::stem(argv[1],i));
        if(c.n<450000)continue;
        cuts::Level a(c),b;
        for(int j=0;j<50 && a.next(b,i,j);++j) std::swap(a,b);
        if(argc>2)break;
    }
}
