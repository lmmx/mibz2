#pragma once
#include "sat.hpp"
namespace directions {
struct Birth{int old,pos;};
struct Stage {
    Forecast& p;Stats& b;const Net& g;Words& w;
    Net expanded,wires,next;
    vector<Birth> starts;
    int start=-1,begin=-1;
    explicit Stage(Forecast& q,Words& words):p(q),b(q.b),g(q.g),w(words){}
    void split(){
        // Node (i,d) is a state devoted to direction d at wire i.
        // Put the actual contact and the turn at the same slot,
        // then discard slots that do not have that direction.
        Net& x=expanded;
        vector<int> side(2*g.order(),-1);
        auto vertex=[&](int i,int d){
            int& j=side[2*i+d];if(j<0)j=x.vertex();return j;
        };
        for(int i=0;i<g.size();i++){
            int d=p.dir[i];auto y=g.e[i];
            int a=vertex(y.at[0],d),c=vertex(y.at[1],d);
            x.add(a,c,y.w,y.label);
        }
        vector<int> turn(p.turns.size(),-1);
        for(int d:{0,1}){ // origins then meetings
            int offset=0,last=-1;
            for(int i=0;i<int(p.turns.size());i++){
                auto t=p.turns[i];
                if(t.at!=last){offset=0;last=t.at;}
                if(p.dir[t.b]==d&&p.dir[t.f]!=d){
                    int a=vertex(t.at,d),c=vertex(t.at,1-d);
                    int k=turn[i]=x.add(a,c,t.w,0);
                    if(!d){
                        if(t.at==p.start){x.mark=k;begin=starts.size();}
                        starts.push_back({t.at,offset});
                    }
                }
                offset+=t.w;
            }
        }
        assert(int(starts.size())==b.count&&x.mark>=0&&begin>=0);
        int prev[2]={-1,-1};
        for(int i=0;i<int(p.turns.size());i++){
            auto t=p.turns[i];
            for(int s:{IN,OUT}){
                int k=s==IN?t.b:t.f;
                if(k!=prev[s]){x.join(k,s);prev[s]=k;}
                if(turn[i]>=0)x.join(turn[i],s);
            }
        }
        // A self-contact occurs once in each side list, even
        // when the other side splits it into several turns.
        b.edges=x.order();
    }
    void classify(Choice& c){
        int n=expanded.order();
        vector<int> out(n,-1),id(n,-1);
        for(int i=0;i<g.size();i++){
            int u=expanded.e[i].at[p.dir[i]?OUT:IN];
            assert(out[u]<0);out[u]=i;c.state[i]=TREE;
        }
        for(int i=0;i<n;i++)if(id[i]<0){
            int k=i;
            while(id[k]<0&&out[k]>=0){
                id[k]=i;k=expanded.e[out[k]].peer(k);
            }
            if(id[k]==i)c.state[out[k]]=OPEN;
            else if(id[k]<0)id[k]=i;
        }
        c.finish(2);
        assert(c.b.keep==b.count+b.meets);
        b.cycles=c.b.opened;
    }
    // All meetings are now independent zips. The output wires
    // occupy both orders by insertion into the original ports.
    void pair(const Net& legs){
        auto& y=wires;int m=b.count;
        y.v.resize(m);
        vector<List> part(legs.size());
        for(int u=m;u<legs.order();u++){
            int a=legs.v[u].l[IN].a,c=legs.v[u].l[OUT].a;
            int x=0,z=0;
            for(int k=0;k<legs.v[u].w;){
                auto i=legs.e[a],j=legs.e[c];int d=std::min(i.w-x,j.w-z);
                assert(i.at[OUT]<m&&j.at[IN]<m&&i.label&&j.label&&d>0);
                int word=w.join(i.label,0,0,j.label);
                int l=y.add(i.at[OUT],j.at[IN],d,word);
                y.append(part[a],{l,l},OUT);y.append(part[c],{l,l},IN);
                k+=d;x+=d;z+=d;
                if(x==i.w){x=0;a=i.next[IN];}
                if(z==j.w){z=0;c=j.next[OUT];}
            }
            assert(a<0&&c<0);
        }
        for(int u=0;u<m;u++)
            for(int s:{IN,OUT})legs.each(u,s,[&](int i){
                assert(!part[i].empty());y.append(y.v[u].l[s],part[i],s);
            });
        y.mark=y.v[begin].l[IN].a;assert(y.v[begin].w==1&&y.n==b.mass);
    }
    void overlay(){
        auto& y=wires;
        next.v.resize(y.size());
        for(int u=0;u<y.order();u++){
            int i=y.v[u].l[IN].a,j=y.v[u].l[OUT].a;
            int x=0,z=0;
            for(int k=0;k<y.v[u].w;){
                auto a=y.e[i],c=y.e[j];int d=std::min(a.w-x,c.w-z);
                int e=next.add(i,j,d,a.label);
                for(int s:{IN,OUT})next.join(e,s);
                if(u==begin){assert(start<0);start=j;next.mark=e;}
                k+=d;x+=d;z+=d;
                if(x==a.w){x=0;i=a.next[IN];}
                if(z==c.w){z=0;j=c.next[OUT];}
            }
            assert(i<0&&j<0);
        }
        int D=g.size()-g.order();
        assert(next.v[start].w==1&&next.order()<=b.count+D);
        assert(next.size()-next.order()<=D&&next.n==b.mass);
        (void)D;
    }
    bool build(bool verify){
        split();Choice c(expanded);classify(c);
        Tree t(c,w);t.run();Resolve z(t);
        if(!z.run())return false;
        if(verify)assert(same(t,z.out));
        b.rot=c.b.loops;b.first=z.out.size();b.second=c.b.labels;b.extra=c.b.pieces;
        pair(z.out);overlay();
        return true;
    }
    void audit()const{
        Table a(g),z(wires);
        vector<int> keep(g.n,-1),st;
        for(int i=0;i<b.count;i++){
            auto v=starts[i];int p=a.base[v.old]+v.pos;
            for(int t=0;t<wires.v[i].w;t++)keep[p+t]=z.base[i]+t;
        }
        assert(keep[a.base[p.start]]==z.mark);
        int seen=0;
        Bytes before,after;
        for(int i=0;i<g.n;i++)if(keep[i]>=0){
            before.clear();after.clear();int j=i;
            do{
                auto e=g.e[a.owner[j]];w.spell(e.label,before,st);j=a.to[j];++seen;
            }while(keep[j]<0);
            int u=keep[i],l=wires.e[z.owner[u]].label;w.spell(l,after,st);
            assert(after==before&&w.len(l)==int(after.size())&&keep[j]==z.to[u]);
        }
        assert(seen==g.n);
        // Old gaps start on the first slot of each nonfirst
        // incoming contact. Follow the path until its last gap.
        int gaps=0,segments=0,remain=0;
        for(int i=0;i<g.order();i++){
            int at=a.base[i];
            g.each(i,IN,[&](int v){
                int j=at;at+=g.e[v].w;
                if(j==a.base[i])return;
                int prev=-1,m=0,t=0;
                while(true){
                    ++m;++gaps;
                    bool same=a.owner[j-1]==a.owner[j];
                    if(keep[j]>=0&&keep[j-1]>=0){
                        assert(m>1&&same&&keep[j-1]+1==keep[j]);
                        if(prev>=0){
                            int x=keep[prev],y=keep[j];
                            assert(y==z.to[x]&&z.owner[x]==z.owner[x-1]);
                            assert(m>=t+2);++segments;
                        }
                        prev=j;t=m;
                    }
                    if(!same)break;
                    j=a.to[j];
                }
                if(prev>=0){
                    int x=keep[prev];assert(z.owner[x]!=z.owner[x-1]);++remain;
                }
            });
        }
        assert(gaps==g.n-g.order());
        // A common origin yields a gap on an origin vertex.
        // Two such origins delimit a gap of the new wire.
        assert(segments==next.n-next.order()&&segments+remain==next.n-b.count);
    }
};
}
