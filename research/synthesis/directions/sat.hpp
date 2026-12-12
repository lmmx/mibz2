#pragma once
#include "../chords/verify.hpp"
#include <random>
namespace directions {
using namespace chords;
using Flags=vector<char>;
// Literals 2i and 2i+1 denote B and F. The transpose of a
// self-dual implication graph is obtained by negating literals.
struct Formula {
    struct Arc {int v,next;};
    int n;
    vector<int> h;
    vector<Arc> e;
    explicit Formula(int m):n(m),h(2*m,-1){}
    int variable(){int u=h.size();h.resize(u+2,-1);return u+1;}
    void step(int x,int y){e.push_back({y,h[x]});h[x]=int(e.size())-1;}
    void imply(int x,int y){
        if(x==y)return;
        step(x,y);if((x^1)!=y)step(y^1,x^1);
    }
    void force(int x){imply(x^1,x);}
    void one(const vector<int>& z){
        int m=z.size();if(m<2)return;
        int a=z[0];
        for(int i=1;i<m;i++){
            imply(z[i],a^1);
            if(i+1==m)return;
            int b=variable();
            imply(a,b);imply(z[i],b);a=b;
        }
    }
    bool solve(Flags& t){
        int m=h.size();
        vector<int> k=h,done,seen(m,-1),st;
        done.reserve(m);
        for(int i=0;i<m;i++)if(seen[i]<0){
            st.push_back(i);seen[i]=1;
            while(!st.empty()){
                int a=st.back(),j=k[a];
                if(j<0){st.pop_back();done.push_back(a);continue;}
                k[a]=e[j].next;int b=e[j].v;
                if(seen[b]<0){st.push_back(b);seen[b]=1;}
            }
        }
        assert(int(done.size())==m);
        std::fill(seen.begin(),seen.end(),-1);
        int id=0;
        for(int i=m-1;i>=0;i--){
            int u=done[i];if(seen[u]>=0)continue;
            st.push_back(u);seen[u]=++id;
            while(!st.empty()){
                int a=st.back();st.pop_back();
                if(seen[a^1]==id)return false;
                for(int j=h[a^1];j>=0;j=e[j].next){
                    int v=e[j].v^1;
                    if(seen[v]<0){st.push_back(v);seen[v]=id;}
                }
            }
        }
        t.resize(n);
        for(int i=0;i<n;i++)t[i]=seen[2*i]<seen[2*i+1];
        return true;
    }
};
struct Turn {int at,b,f,w;};
struct Stats {
    int count=0,peak=0,mass=0,meets=0,queries=0,vars=0,clauses=0;
    int seed=0,bad=0,edges=0,double_pass=0,cycles=0,rot=0;
    int first=0,second=0,chosen=0,extra=0;
};
struct Forecast {
    const Net& g;
    int start;
    Flags dir;
    vector<Turn> turns;
    Stats b;
    Forecast(const Net& a,int s):g(a),start(s),dir(g.size()){
        assert(g.v[s].w==1&&g.n>1);
        for(int i=0;i<g.order();i++){
            int l=g.v[i].l[IN].a,r=g.v[i].l[OUT].a;
            int x=0,y=0;
            for(int at=0;at<g.v[i].w;){
                if(at==x){x+=g.e[l].w;}
                if(at==y){y+=g.e[r].w;}
                int k=std::min(x,y);
                turns.push_back({i,l,r,k-at});
                if(x==k)l=g.e[l].next[IN];
                if(y==k)r=g.e[r].next[OUT];
                at=k;
            }
            assert(l<0&&r<0);
        }
    }
    void suffix(bool forward=true){
        // Ascending coordinates by original contact creation is
        // unnecessary. Offsets within each local list suffice.
        vector<int> rem(g.size());
        for(int u=0;u<g.order();u++){
            int x=g.v[u].w;
            g.each(u,OUT,[&](int i){x-=g.e[i].w;rem[i]=x;});
        }
        for(int u=0;u<g.order();u++){
            int x=g.v[u].w;
            g.each(u,IN,[&](int i){x-=g.e[i].w;dir[i]=rem[i]==0&&(x!=0||forward);});
        }
        // The right-end rule can be recovered from contact
        // lengths alone. The last contact leaves a tie at both
        // ends and can take either prediction.
        dir[g.v[start].l[OUT].a]=1;dir[g.v[start].l[IN].a]=0;
    }
    bool legal(const Flags& x)const{
        if(!x[g.v[start].l[OUT].a]||x[g.v[start].l[IN].a])return false;
        for(int i=0;i<g.order();i++)for(int s:{IN,OUT}){
            int used=0;g.each(i,s,[&](int j){used+=x[j]!=s;});
            if(used>1)return false;
        }
        return true;
    }
    Stats score(const Flags& x)const{
        Stats t;
        for(auto a:turns){
            if(!x[a.b]&&x[a.f]){
                t.mass+=a.w;++t.count;t.peak=std::max(t.peak,a.w);
            }
            if(x[a.b]&&!x[a.f])++t.meets;
        }
        return t;
    }
    bool solve(int cap,Flags& x){
        Formula r(g.size());
        r.force(2*g.v[start].l[OUT].a+1);r.force(2*g.v[start].l[IN].a);
        vector<int> ids;
        for(int i=0;i<g.order();i++)for(int s:{IN,OUT}){
            ids.clear();g.each(i,s,[&](int j){ids.push_back(2*j+1-s);});r.one(ids);
        }
        for(auto v:turns)if(v.w>cap&&v.at!=start)r.imply(2*v.f+1,2*v.b+1);
        ++b.queries;b.vars+=r.h.size()/2;b.clauses+=r.e.size();
        if(!r.solve(x))return false;
        assert(legal(x)&&score(x).peak<=std::max(1,cap));return true;
    }
    void best(){
        suffix();int h=score(dir).peak;
        Flags x;
        int l=0;
        while(l+1<h){
            int c=(l+h)/2;
            if(solve(c,x)){dir=x;h=c;}else l=c;
        }
        assert(h==score(dir).peak);
    }
    void check(int mode){
        assert(legal(dir));
        auto s=score(dir);b.count=s.count;b.mass=s.mass;b.peak=s.peak;b.meets=s.meets;
        assert(b.mass>0&&2*b.mass<=g.n&&2*b.count<=g.size());
        if(mode==2)assert(b.peak>=1);
    }
    int brute(){
        Flags x(dir.size());
        int k=dir.size(),ans=g.n;
        for(int m=0;m<(1<<k);m++){
            for(int i=0;i<k;i++)x[i]=(m>>i)&1;
            if(legal(x))ans=std::min(ans,score(x).peak);
        }
        return ans;
    }
};
}
