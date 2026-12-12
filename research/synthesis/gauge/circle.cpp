#include <cstring>
#include <map>
#include "schedule.hpp"
#include <queue>
using namespace gauge;
struct Unmarked {
    static constexpr int inf=100000000;
    const Net& g;
    vector<int> top[2];
    bool finite=true;
    Unmarked(const Net& a):g(a){
        for(int s:{0,1})run(s);
    }
    void run(int s){
        int n=g.order();
        vector<int> next(n),letter(n);
        for(int i=0;i<n;i++){
            auto e=g.e[g.v[i].l[s].a];letter[i]=e.label;next[i]=e.at[1-s];
        }
        auto& d=top[s];
        d.assign(n,inf);
        using Item=std::pair<int,int>;
        std::priority_queue<Item,vector<Item>,std::greater<Item>> q;
        // Compare ultimately periodic references. Two prefixes of
        // 3n equal letters suffice. Use a shorter provisional cap
        // when propagation settles all distances within it.
        for(int cap=64;;cap*=2){
            int stop=min(cap,3*n);
            for(auto e:g.e){
                int u=e.at[s],i=u,j=e.at[1-s];
                if(d[u]==0)continue;
                int a=0;
                if(letter[i]==e.label){
                    i=next[i];++a;
                    while(i!=j&&a<stop&&letter[i]==letter[j]){
                        i=next[i];j=next[j];++a;
                    }
                    if(i==j||a==stop)a=inf;
                }
                if(a<d[u]){d[u]=a;q.emplace(a,u);}
            }
            while(!q.empty()){
                auto [k,u]=q.top();q.pop();
                if(d[u]<k)continue;
                g.each(u,1-s,[&](int j){
                    int v=g.e[j].at[s];
                    if(d[v]>k+1){d[v]=k+1;q.emplace(k+1,v);}
                });
            }
            int mx=*std::max_element(d.begin(),d.end());
            if(mx<stop||stop>=3*n){finite&=mx<inf;break;}
        }
    }
    // Dense lower bound with arbitrary start phase and no return
    // constraint. An independent height is allowed on every visit.
    int bound(const Orbit& a,int cap,bool check)const{
        int n=a.es.size();assert(n==g.n);
        if(!finite)return (n+cap-1)/cap;
        vector<int> right,left,m;
        for(int j=0;j<=n;j++){
            int v=g.e[a.es[j%n]].at[OUT];
            left.push_back(j-top[IN][v]);right.push_back(j+top[OUT][v]);
            if(j)assert(left[j]>=left[j-1]&&right[j]>=right[j-1]);
        }
        m=left;
        for(int i=n-1;i>=0;i--)m[i]=max(m[i],m[i+1]-cap);
        int y=right[0],k=0;
        for(int j=1;j<=n;j++)if(m[j]>y){
            ++k;y=min(y+cap,right[j]);assert(y>=m[j]);
        }
        if(check){
            vector<int> t(right[0]-left[0]+1);
            for(int i=1;i<=n;i++){
                vector<int> z(right[i]-left[i]+1,inf);
                for(int x=left[i-1];x<=right[i-1];x++)
                    for(int u=max(x,left[i]);u<=min(right[i],x+cap);u++)
                        z[u-left[i]]=min(z[u-left[i]],t[x-left[i-1]]+(x!=u));
                t.swap(z);
            }
            assert(*std::min_element(t.begin(),t.end())==k);
        }
        return max(k,(n+cap-1)/cap);
    }
    void validate()const{
        int n=g.order();
        for(int s:{OUT,IN}){
            vector<int> w(n,0),d(n,inf);
            for(int k=0;k<=3*n;k++){
                std::map<std::pair<int,int>,int> keys;
                vector<int> z(n,-2);
                for(auto e:g.e){
                    int u=e.at[s],v=e.at[1-s];
                    auto t=keys.emplace(std::make_pair(e.label,w[v]),int(keys.size())).first;
                    if(w[v]<0)z[u]=-1;
                    else if(z[u]==-2)z[u]=t->second;
                    else if(z[u]!=t->second)z[u]=-1;
                }
                w.swap(z);
                for(int i=0;i<n;i++)if(w[i]<0)d[i]=min(d[i],k);
            }
            assert(d==top[s]);
        }
    }
};
int checked=0,unbounded=0,full=0;
void work(const Column& c,int id=-1){
    Net g;g.load(c);Orbit a(g);
    if(int(a.es.size())!=c.n){assert(id<0);return;}
    ++full;Bounds b(g);bool valid=b.run();assert(valid);
    Unmarked z(g);
    if(id<0){z.validate();++checked;}
    if(!z.finite)++unbounded;
    for(int s:{OUT,IN})for(int j=0;j<g.order();j++)assert(z.top[s][j]>=b.h[s].depth[j]);
    int t=z.bound(a,c.n,id<0),q=z.bound(a,8,id<0),k=z.bound(a,16,id<0);
    assert(t<=a.optimum(b,c.n)&&q<=a.optimum(b,8)&&k<=a.optimum(b,16));
    if(id>=0)std::cout<<id<<','<<c.n<<','<<z.finite<<','<<t<<','<<q<<','<<k<<','<<
        *std::max_element(z.top[0].begin(),z.top[0].end())<<','<<*std::max_element(z.top[1].begin(),z.top[1].end())<<'\n';
}
int main(int argc,char**argv){
    if(argc==1)synthetic([](const Column& c){work(c);});
    else{
        std::cout<<"block,n,finite,lower,lower8,lower16,amax,bmax\n";
        for(int i=0;i<431;i++)work(read(stem(argv[1],i)),i);
    }
    std::cerr<<full<<" full "<<unbounded<<" infinite "<<checked<<" by refinement\n";
}
