#pragma once
#include "sat.hpp"
namespace directions {
struct Pivot {
    Forecast& p;const Net& g;
    vector<int> choice;
    vector<std::array<int,2>> edge;
    int flips=0,tried=0,improved=0,rounds=0;
    int start,stop,tax;
    long long value=0,base=0;
    explicit Pivot(Forecast& f,int fixed=0):p(f),g(f.g),tax(fixed){
        choice.assign(g.order()*2,-1);edge.resize(g.size());
        for(int i=0;i<g.order();i++)for(int s:{0,1}){
            int a=0;g.each(i,s,[&](int j){
                if(p.dir[j]!=s)choice[2*i+s]=j;
                edge[j][s]=a;a+=g.e[j].w;
            });
        }
        start=g.v[p.start].l[OUT].a;stop=g.v[p.start].l[IN].a;
        auto x=p.score(p.dir);value=base=x.mass+1ll*tax*x.count;
    }
    int port(int i,int s)const{return g.e[i].at[s]*2+s;}
    int cost(int v)const{
        int a=choice[v&~1],c=choice[v|1];
        if(a<0||c<0)return 0;
        int x=edge[a][OUT],y=edge[c][IN];
        int k=std::min(x+g.e[a].w,y+g.e[c].w)-std::max(x,y);
        return k>0?k+tax:0;
    }
    // Move the unique unclaimed port across one contact.
    int move(int j){
        ++flips;
        int a=port(j,p.dir[j]),c=port(j,!p.dir[j]);
        assert(choice[a]<0&&choice[c]==j);
        value-=cost(c);choice[c]=-1;
        choice[a]=j;value+=cost(a);p.dir[j]^=1;
        return c;
    }
    struct Node {int here,back,edge;};
    vector<Node> st;
    void visit(int root){
        assert(choice[root]<0);
        long long best=value;int target=root;
        auto enter=[&](int a,int b){
            st.push_back({a,b,g.v[a/2].l[a&1].a});++tried;
            if(value<best){best=value;target=a;}
        };
        enter(root,-1);
        while(!st.empty()){
            auto& t=st.back();
            int j=t.edge;
            if(j<0){
                if(t.back>=0)move(t.back);
                st.pop_back();continue;
            }
            t.edge=g.e[j].next[t.here&1];
            if(j==t.back||j==start||j==stop)continue;
            enter(move(j),j);
        }
        if(target!=root){
            ++improved;
            vector<int> path;
            for(int a=target;a!=root;){
                int j=choice[a];path.push_back(j);
                a=port(j,1-(a&1));
            }
            while(!path.empty()){move(path.back());path.pop_back();}
        }
        assert(value==best);
    }
    void run(int limit){
        for(int k=0;k<limit;k++){
            auto init=value;vector<int> roots;
            for(int i=0;i<int(choice.size());i++)if(choice[i]<0)roots.push_back(i);
            if(k%2)std::reverse(roots.begin(),roots.end());
            for(int v:roots)visit(v);
            auto s=p.score(p.dir);
            assert(value==s.mass+1ll*tax*s.count&&p.legal(p.dir));
            assert(value<=init);++rounds;
            if(init==value)break;
        }
    }
    bool stable()const{
        // Exhaust all assignments differing only within one split
        // tree. Intended for tiny input.
        int n=g.size();if(n>13)return true;
        DSU d(2*g.order());
        for(int i=0;i<n;i++)d.insert(port(i,OUT),port(i,IN),false);
        for(int m=1;m<(1<<n);m++){
            int a=-1;Flags x=p.dir;bool same=true;
            for(int i=0;i<n;i++)if(m>>i&1){
                int v=d.root(port(i,OUT));
                if(a>=0&&v!=a){same=false;break;}
                x[i]^=1;a=v;
            }
            if(!same||!p.legal(x))continue;
            auto s=p.score(x);if(s.mass+1ll*tax*s.count<value)return false;
        }
        return true;
    }
};
}
