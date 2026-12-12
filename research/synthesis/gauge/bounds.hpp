#pragma once
#include "../chords/verify.hpp"
namespace gauge {
using namespace chords;
// Language of walks from each vertex to p, with symbols reversed
// and arcs reversed for common pasts.
struct Horizon {
    vector<int> dist,first,parent,depth,edge;
    long long probes=0;
    int root=-1,side=0;
    bool acquire(const Net& g,int s){
        int n=g.order();
        side=s;root=g.e[g.mark].at[IN];
        first.assign(n,0);parent.assign(n,-1);dist.assign(n,-1);edge.assign(n,-1);
        vector<int> q{root};
        dist[root]=0;
        for(int i=0;i<int(q.size());i++){
            int x=q[i];
            g.each(x,1-s,[&](int k){
                auto e=g.e[k];int u=e.at[s];
                if(dist[u]>=0)return;
                parent[u]=x;edge[u]=k;first[u]=e.label;
                dist[u]=1+dist[x];q.push_back(u);
            });
        }
        if(int(q.size())!=n)return false;
        depth=dist;
        // C(x) compared with a C(y). Comparisons cease at the
        // currently best upper bound. Equal handles share a suffix.
        for(int k=0;k<g.size();k++){
            auto e=g.e[k];int x=e.at[s],y=e.at[1-s];
            if(edge[x]==k||!depth[x])continue;
            int len=0;
            ++probes;
            if(first[x]==e.label){
                ++len;
                for(int i=parent[x];len<depth[x];i=parent[i],y=parent[y]){
                    if(i==y){len=depth[x];break;}
                    ++probes;
                    if(first[i]!=first[y])break;
                    ++len;
                }
            }
            depth[x]=len;
        }
        // Unit shortest paths from all local disagreements with
        // their offsets as source distances.
        vector<int> head(n,-1);
        struct Item{int i,j;};vector<Item> list;list.reserve(2*n);
        auto add=[&](int v){
            int& h=head[depth[v]];list.push_back({v,h});h=int(list.size())-1;
        };
        for(int i=0;i<n;i++)add(i);
        for(int d=0;d<n;d++){
            for(int j=head[d];j>=0;j=list[j].j){
                int x=list[j].i;
                if(depth[x]!=d)continue;
                g.each(x,1-s,[&](int k){
                    int y=g.e[k].at[s];
                    if(depth[y]>d+1){depth[y]=d+1;add(y);}
                });
            }
        }
        return true;
    }
    void append(int u,int skip,int k,Bytes& w)const{
        assert(k>=0&&skip>=0&&k+skip<=depth[u]);
        if(!k)return;
        for(int i=0;i<skip;i++)u=parent[u];
        int a=w.size();
        for(int i=0;i<k;i++){
            w.push_back(Byte(first[u]-1));u=parent[u];
        }
        if(side==IN)std::reverse(w.begin()+a,w.end());
    }
};
struct Bounds {
    const Net& g;
    Horizon h[2];
    vector<int> lo,hi;
    int root=-1;
    explicit Bounds(const Net& n):g(n){}
    bool run(){
        if(!h[OUT].acquire(g,OUT)||!h[IN].acquire(g,IN))return false;
        root=h[OUT].root;
        hi=h[IN].depth;lo=h[OUT].depth;
        for(auto& v:lo)v=-v;
        return true;
    }
    bool valid(const vector<int>& x)const{
        for(int i=0;i<g.order();i++)if(x[i]<lo[i]||x[i]>hi[i])return false;
        for(auto e:g.e)if(x[e.at[IN]]>x[e.at[OUT]]+1)return false;
        return true;
    }
    // Produce just the uncancelled letters for one initial arc.
    // When x,y are positive the result is the left part of
    // suffix(u) W. When negative take the right part of W prefix(v).
    void emit(const vector<int>& a,int k,Bytes& out)const{
        auto e=g.e[k];int u=e.at[OUT],v=e.at[IN],x=a[u],y=a[v],d=1+x-y;
        assert(d>=0);
        if(!d)return;
        if(y>0){
            h[IN].append(u,y-1,d,out);
        }else if(x<0){
            h[OUT].append(v,-1-x,d,out);
        }else{
            h[IN].append(u,0,x,out);
            out.push_back(Byte(e.label-1));
            h[OUT].append(v,0,-y,out);
        }
    }
    // Independent check by free reduction on references.
    void letters(int u,int d,vector<int>& z)const{
        int s=d>0?IN:OUT,b=z.size();
        for(int i=0;i<std::abs(d);i++){
            z.push_back(d>0?h[s].first[u]:-h[s].first[u]);
            u=h[s].parent[u];
        }
        std::reverse(z.begin()+b,z.end());
    }
    static void reduce(vector<int>& w,int d){
        if(!w.empty()&&w.back()==-d)w.pop_back();
        else w.push_back(d);
    }
    bool positive(const vector<int>& a,bool check=false)const{
        vector<int> x,y;Bytes b;
        for(int i=0;i<g.size();i++){
            auto e=g.e[i];int u=e.at[OUT],v=e.at[IN];
            x.clear();y.clear();
            letters(u,a[u],x);reduce(x,e.label);
            letters(v,a[v],y);
            for(int k=int(y.size())-1;k>=0;k--)reduce(x,-y[k]);
            if(std::any_of(x.begin(),x.end(),[](int z){return z<0;}))return false;
            if(check){
                b.clear();emit(a,i,b);
                assert(b.size()==x.size());
                for(int j=0;j<int(b.size());j++)assert(x[j]==b[j]+1);
            }
        }
        return true;
    }
    // Extremum with fixed upper/lower word size. All vertices
    // initially at their one-sided bound. Relax along reverse arcs.
    vector<int> capped(int s,int cap)const{
        assert(cap>=1);
        int n=g.order();
        vector<int> z=h[s].depth;
        vector<int> cur(n,-1);
        struct Entry{int i,prev;};vector<Entry> q;
        auto offer=[&](int i){
            auto& p=cur[z[i]];q.push_back({i,p});p=q.size()-1;
        };
        for(int i=0;i<n;i++)offer(i);
        for(int d=0;d<n;d++)while(cur[d]>=0){
            auto v=q[cur[d]];cur[d]=v.prev;
            if(z[v.i]!=d)continue;
            for(int side:{0,1}){
                int k=side==s?cap-1:1;
                g.each(v.i,side,[&](int j){
                    int y=g.e[j].at[1-side];
                    if(d+k<z[y]){z[y]=d+k;offer(y);}
                });
            }
        }
        if(s==OUT)for(auto& v:z)v=-v;
        return z;
    }
};
}
