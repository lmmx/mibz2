#include "../differences/tree.hpp"
#include <map>
#include <string>
#include <limits>
using namespace tree;
struct Choice {
    long long slots=0, stops=0, groups=0, switches=0, mixed=0;
    int maxDepth=0, maxGroup=0;
    void add(int t,int r,int s,int d){
        if(t==0||t==r)return;
        groups++;slots+=r;stops+=t;
        switches+=s;mixed+=std::min(t,r-t);
        maxDepth=std::max(maxDepth,d);maxGroup=std::max(maxGroup,r);
    }
    std::string str()const{
        std::ostringstream b;b<<','<<slots<<','<<stops<<','<<groups<<','<<switches<<','<<mixed<<','<<maxDepth<<','<<maxGroup;return b.str();
    }
};
static constexpr int depth[]={0,1,2,3,4,6,8,12,16,24,32,64,128,256,512,1024};
struct Oracle {
    int n,m=0,wires=0,in=0,changes=0,longest=0,atH=0,adjH=0,realH=0,realW=0,splits=0,types=0;
    int sparse=0,depthWork=0,holePairs=0;
    vector<Choice> a=vector<Choice>(std::size(depth));
    explicit Oracle(const Column& c,int limit=16):n(c.n){
        Truth z(c);assert(int(z.row.size())==n);
        vector<int> lcp(n);
        int d=0;
        for(int x:z.row){
            if(x==0){d=0;continue;}
            int y=z.row[(z.pos[x]+d)%n],v=z.row[(z.pos[x-1]+d)%n];
            while(z.f[y]==z.f[v]){y=z.next[y];v=z.next[v];assert(++d<n);}
            lcp[x]=d;
            if(d)--d;
        }
        vector<int> first(n,-1),len(n),dist(n),start(n),out(n),rank(n,-1);
        for(auto r:c.runs)if(r.len>limit){
            for(int i=0;i<r.len;i++){
                int y=r.source+i;
                if(y==c.primary)continue;
                first[y]=(i==0||y==c.primary+1)?y:first[y-1];
                wires+=first[y]==y;
            }
        }
        vector<int> r,l;
        int h=n;
        for(int x=0;x<n;x++){
            h=std::min(h,lcp[x]);
            if(first[x]<0){l.push_back(h);r.push_back(x);rank[x]=m++;h=n;}
        }
        assert(rank[c.primary]>=0);
        int s=c.primary;
        for(int x:z.row) {
            if(first[x]<0)s=x;
            start[x]=s;len[x]=z.pos[x]-z.pos[s];
            if(first[z.next[x]]<0)out[s]=1+len[x];
        }
        vector<int> val(m);
        // Ordinal of each distinct U followed by the final letter.
        // Equality is constant on a label prefix in the sorted source list.
        std::map<int,int> last;
        vector<std::pair<int,int>> stack;
        struct Slot {int id,s,e;};
        vector<Slot> group;
        for(int i=0;i<m;i++){
            int leni=out[r[i]];
            assert(leni>0);
            // Each set of starts with length >= k contributes a sorted
            // list after ignoring starts of shorter words.
            while(!stack.empty()&&stack.back().first>l[i]){
                auto [k,id]=stack.back();stack.pop_back();last.erase(k);
                group[id].e=i;
            }
            if(!last.count(leni)){
                last[leni]=types;
                int j=i;
                // Use a separate RMQ below to include earlier extensions.
                group.push_back({leni,j,m});
                ++types;
                // Keep the open dictionary prefixes sorted by length.
                auto it=std::lower_bound(stack.begin(),stack.end(),std::pair{leni,-1});
                stack.insert(it,{leni,types-1});
            }
            val[i]=last[leni];
            realW+=!i||val[i]!=val[i-1];
            splits+=!i||leni!=out[r[i-1]]||l[i]<leni;
        }
        assert(splits==realW);
        int base=1;
        while(base<m)base*=2;
        vector<int> mi(2*base,n+1);
        for(int j=0;j<m;j++)mi[base+j]=l[j];
        for(int j=base-1;j;j--)mi[j]=std::min(mi[2*j],mi[2*j+1]);
        auto minL=[&](int lo,int hi){
            int k=n;
            for(lo+=base,hi+=base;lo<hi;lo/=2,hi/=2){
                if(lo&1)k=std::min(k,mi[lo++]);
                if(hi&1)k=std::min(k,mi[--hi]);
            }
            return k;
        };
        for(int y=0;y<n;y++){
            bool seed=y==0||first[y]==y||(first[y]<0&&first[y-1]>=0);
            bool jump=seed;
            if(!seed && first[y]>=0){
                // A second pass below follows the inherited discontinuity.
                jump=len[y]!=len[y-1]||lcp[start[y]]<len[y]||start[y-1]+1!=start[y];
            }
            if(seed)++in;
            if(jump)++changes;
            dist[y]=jump?1:0;
        }
        int prev=-1;
        for(int x:z.row){
            if(first[x]>=0&&first[x]!=x){
                assert((dist[x]>0)==(dist[z.prev[x]]>0));
                if(dist[x])dist[x]=dist[z.prev[x]]+1;
            }
            longest=std::max(longest,dist[x]);
        }
        for(int x=0;x<n;x++){
            if(first[z.next[x]]>=0)continue;
            if(dist[x])++atH;
            int i=rank[start[x]];
            assert(i>=0);
            int id=val[i];
            if(prev<0 || prev+1!=x || z.f[x]!=z.f[prev] || dist[x])++adjH;
            if(prev<0 || val[rank[start[prev]]]!=id)++realH;
            prev=x;
        }
        assert(atH<=m && realH<=adjH);
        for(auto [k,i,e]:group) {
            int lo=0,hi=i;
            while(lo<hi){
                int b=(lo+hi)/2;
                if(minL(b+1,i+1)>=k)hi=b;else lo=b+1;
            }
            if(e-lo<=1)continue;
            int pos=-1,d=n;
            struct Active {int t=0,r=0,s=0;};
            std::array<Active,std::size(depth)> act{};
            for(int j=lo;j<e;j++){
                d=std::min(d,l[j]);
                int zlen=out[r[j]];if(zlen<k)continue;
                bool stop=zlen==k;
                bool toggle=pos>=0&&stop!=(out[r[pos]]==k);
                if(pos>=0){
                    assert(d>=k);
                    if(toggle){sparse++;depthWork=std::max(depthWork,d-k+1);}
                }
                for(size_t u=0;u<a.size();u++) {
                    auto& x=act[u];
                    if(pos>=0&&d<k+depth[u]){
                        a[u].add(x.t,x.r,x.s,k);x=Active{};
                    }else x.s+=toggle;
                    x.t+=stop;++x.r;
                }
                d=n;pos=j;++holePairs;
            }
            for(size_t u=0;u<a.size();u++) {
                auto x=act[u];a[u].add(x.t,x.r,x.s,k);
            }
        }
        assert(sparse==a[0].switches);
    }
};
int main(int argc,char** argv){
    assert(argc>=2);
    std::cout<<"block,n,m,wires,seeds,all_changes,max_path,at_h,adj_h,real_h,real_w,types,all_switches,max_needed,slots,k,mixed,stops,groups,switches,minority,longest,max_group\n";
    for(int i=0;i<(argc>=3?std::atoi(argv[2]):431);i++){
        auto c=read(stem(argv[1],i));if(c.n<500000)continue;
        Oracle o(c);
        for(size_t u=0;u<o.a.size();u++)std::cout<<i<<','<<o.n<<','<<o.m<<','<<o.wires<<','<<o.in<<','<<o.changes<<','<<o.longest<<','<<o.atH<<','<<o.adjH<<','<<o.realH<<','<<o.realW<<','<<o.types<<','<<o.sparse<<','<<o.depthWork<<','<<o.holePairs<<','<<depth[u]<<o.a[u].str()<<'\n';
    }
}
