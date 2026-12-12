#pragma once
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <vector>
namespace selectq {
using std::vector;
using Price=int64_t;
constexpr Price INF=Price(1)<<55;
struct Flow {
    struct Edge {int to,index;Price cap;};
    vector<vector<Edge>> g;
    vector<int> d,ptr,queue;
    int source,sink;
    Price offset=0;
    Flow(int n):g(n+2),d(n+2),ptr(n+2),queue(n+2),source(n),sink(n+1){}
    void add(int i,int j,Price z){
        if(i==j||z==0)return;
        assert(z>0);
        int k=g[i].size(),l=g[j].size();
        g[i].push_back({j,l,z});g[j].push_back({i,k,0});
    }
    void unary(int i,Price z){
        if(z>0)add(i,sink,z);
        if(z<0){offset+=z;add(source,i,-z);}
    }
    bool bfs(){
        std::fill(d.begin(),d.end(),-1);
        d[source]=0;queue[0]=source;
        int r=1;
        for(int l=0;l<r;l++){
            int i=queue[l];
            for(auto a:g[i])if(a.cap>0&&d[a.to]<0){
                queue[r++]=a.to;d[a.to]=d[i]+1;
            }
        }
        return d[sink]>=0;
    }
    Price dfs(int a,Price f){
        if(a==sink)return f;
        for(int& j=ptr[a];j<int(g[a].size());++j){
            auto& e=g[a][j];int b=e.to;
            if(!e.cap||d[b]!=d[a]+1)continue;
            Price t=dfs(b,std::min(f,e.cap));
            if(t){e.cap-=t;g[b][e.index].cap+=t;return t;}
        }
        return 0;
    }
    Price solve(){
        Price sum=offset;
        while(bfs()){
            std::fill(ptr.begin(),ptr.end(),0);
            while(Price a=dfs(source,INF))sum+=a;
        }
        return sum;
    }
};
}
