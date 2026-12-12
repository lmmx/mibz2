#pragma once
#include "network.hpp"
namespace chords {
enum Status:unsigned char {EXTERIOR=0,TREE=1,OPEN=2};
// Vertices of the bipartite graph are the two separate local
// incidence lists of each junction. Orient to charge at most one
// arc to each such list. Cycles of length two are allowed.
struct Split {
    struct X {int d=0,q=0;};
    vector<X> x;
    vector<int> work;
    vector<int8_t> here;
    int rings=0;
    static int pos(const Arc& a,int s){return a.at[s]*2+s;}
    bool arrange(const Net& g,bool omit){
        x.resize(2*g.order());here.resize(g.size(),-1);
        for(int i=0;i<g.size();i++)if(!omit||g.mark!=i)
            for(int s:{0,1}){
                auto& u=x[pos(g.e[i],s)];++u.d;u.q^=i;
            }
        auto take=[&](int j,int i){
            int s=j&1;
            assert(here[i]<0&&pos(g.e[i],s)==j);
            here[i]=s;
            int k=pos(g.e[i],1-s);
            for(int y:{j,k}){auto& z=x[y];--z.d;z.q^=i;}
            return k;
        };
        int n=x.size();
        for(int i=0;i<n;i++)if(x[i].d==1)work.push_back(i);
        for(size_t t=0;t<work.size();t++){
            int j=work[t];if(!x[j].d)continue;
            int k=take(j,x[j].q);if(x[k].d==1)work.push_back(k);
        }
        for(auto u:x)if(u.d&&u.d!=2)return false;
        for(int i=0;i<n;i++)if(x[i].d==2){
            int a=-1;
            g.each(i/2,i&1,[&](int j){if((!omit||j!=g.mark)&&here[j]<0)a=j;});
            assert(a>=0);++rings;
            int k=take(i,a);
            while(x[k].d)k=take(k,x[k].q);
        }
        return true;
    }
};
struct DSU {
    vector<int> parent;
    vector<char> used;
    explicit DSU(int n):parent(n,-1),used(n){}
    int root(int i){
        while(parent[i]>=0){
            int j=parent[i];
            if(parent[j]>=0)parent[i]=parent[j];
            i=j;
        }
        return i;
    }
    Status insert(int i,int j,bool accept_loop){
        i=root(i);j=root(j);
        if(i==j){
            if(used[i]||!accept_loop)return EXTERIOR;
            used[i]=true;return OPEN;
        }
        if(used[i]&&used[j])return EXTERIOR;
        if(parent[j]<parent[i])std::swap(i,j);
        parent[i]+=parent[j];parent[j]=i;used[i]|=used[j];return TREE;
    }
};
struct Choice {
    const Net& g;Bill b;vector<Status> state;
    explicit Choice(const Net& o):g(o),state(g.size(),EXTERIOR){}
    void greedy(bool loops){
        vector<int> t;
        for(int i=0;i<g.size();i++)if(i!=g.mark)t.push_back(i);
        std::stable_sort(t.begin(),t.end(),[&](int i,int j){return g.e[i].w>g.e[j].w;});
        DSU d(g.order());
        for(int i:t){
            auto a=g.e[i];state[i]=d.insert(a.at[0],a.at[1],loops);
        }
    }
    // Extend one of the two orientations. Discover its components
    // without outside queries and remember one non-tree arc per
    // cyclic component. Grow these components simultaneously.
    bool supplement(const vector<int8_t>& side,int winner){
        int n=g.order();
        vector<int> name(n,-1),members,base,front;
        vector<char> active;
        for(int i=0;i<n;i++)if(name[i]<0){
            int r=base.size();base.push_back(members.size());
            active.push_back(false);members.push_back(i);name[i]=r;
            for(int j=base[r];j<int(members.size());j++){
                int u=members[j];
                g.incident(u,[&](int a){
                    if(side[a]!=winner||state[a]!=EXTERIOR)return;
                    int v=g.e[a].peer(u);
                    if(name[v]<0){
                        name[v]=r;members.push_back(v);state[a]=TREE;
                    }else{
                        assert(name[v]==r&&!active[r]);
                        active[r]=true;front.push_back(r);state[a]=OPEN;
                    }
                });
            }
        }
        base.push_back(n);
        bool find=front.empty();
        if(find){front.push_back(0);active[0]=true;}
        for(int x=0;x<int(front.size());x++){
            int r=front[x];
            for(int j=base[r];j<base[r+1];j++){
                int u=members[j];
                g.incident(u,[&](int a){
                    if(a==g.mark||state[a]!=EXTERIOR)return;
                    int t=name[g.e[a].peer(u)];
                    if(!active[t]){
                        front.push_back(t);active[t]=true;state[a]=TREE;
                    }
                });
            }
        }
        if(front.size()!=active.size())return false;
        if(find)for(int i=0;i<g.size();i++)if(i!=g.mark&&state[i]==EXTERIOR){
            state[i]=OPEN;break;
        }
        return true;
    }
    bool extend(bool flip){
        Split z;
        if(!z.arrange(g,true))return false;
        for(int i=0;i<g.size();i++)if(i!=g.mark){
            int s=z.here[i];assert(s>=0);
            b.orientation[s]+=g.e[i].w;++b.votes[s];
        }
        int winner=(b.orientation[1]>b.orientation[0])^flip;
        b.seed=b.votes[winner];
        return supplement(z.here,winner);
    }
    bool aliases(int first_new){
        vector<int8_t> direct(g.size(),0);
        for(int i=0;i<g.size();i++)
            if(g.e[i].label<first_new&&g.e[i].w>1){direct[i]=1;++b.seed;}
        if(!supplement(direct,1))return false;
        return finish(2);
    }
    // max weight pseudoforest (0), heavier or lighter class (1,2),
    // max weight spanning forest without powers (3).
    bool run(int how){
        if(how==0||how==3)greedy(how==0);
        else if(!extend(how==2))return false;
        return finish(how);
    }
    bool finish(int how){
        b.rank=g.size()-g.order();
        for(int i=0;i<g.size();i++){
            auto s=state[i];
            b.tree+=s==TREE;b.opened+=s==OPEN;b.keep+=s==EXTERIOR;
            if(s!=EXTERIOR)b.mass+=g.e[i].w;
        }
        b.chosen=b.tree+b.opened;b.extension=b.chosen-b.seed;
        assert(state[g.mark]==EXTERIOR&&b.keep>0);
        if(how<=1)assert(2*b.mass>=g.n-1);
        return true;
    }
    long long best(DSU d,int i,bool loops)const{
        if(i==g.size())return 0;
        long long x=best(d,i+1,loops);auto a=g.e[i];
        if(i!=g.mark&&d.insert(a.at[0],a.at[1],loops)!=EXTERIOR)
            x=std::max(x,best(d,i+1,loops)+a.w);
        return x;
    }
};
}
