#pragma once
#include "fringe.hpp"
#include <random>
namespace masks {
struct Table {
    vector<int> id[2],start[2],next;
    explicit Table(const Graph& g):next(g.slots(),-1){
        for(int s:{OUT,IN}){
            id[s].resize(g.slots(),-1);
            start[s].resize(g.size(),-1);
            for(int i=0;i<g.order();i++){
                int a=g.base[i],end=a+g.v[i].w;
                g.each(i,s,[&](int j){
                    assert(start[s][j]<0);
                    for(int k=0;k<g.e[j].w;k++){
                        while(a<end&&!g.ports[s].get(a))++a;
                        assert(a<end);
                        id[s][a]=j;if(!k)start[s][j]=a;
                        ++a;
                    }
                });
                while(a<end)assert(!g.ports[s].get(a++));
            }
        }
        for(int i=0;i<g.size();i++){
            int x=start[OUT][i],y=start[IN][i];
            for(int k=0;k<g.e[i].w;k++){
                while(id[OUT][x]!=i)++x;
                while(id[IN][y]!=i)++y;
                next[x++]=y++;
            }
        }
    }
};
struct Interruptions {
    vector<int> run;
    int gaps=0,mass=0;
    explicit Interruptions(const vector<int>& side):run(side.size(),-1){
        for(int i=0;i<int(side.size());){
            if(side[i]>=0){++i;continue;}
            int x=i;
            while(i<int(side.size())&&side[i]<0)++i;
            if(x>0&&i<int(side.size())&&side[x-1]==side[i]){
                mass+=i-x;
                std::fill(run.begin()+x,run.begin()+i,gaps++);
            }
        }
    }
    void audit(const Interruptions& old,const vector<int>& lift,bool indivisible)const{
        assert(mass<=old.mass&&gaps<=old.gaps);
        vector<int> assigned(old.gaps,-1),used(old.mass?old.run.size():0);
        for(int i=0;i<int(run.size());i++)if(run[i]>=0){
            int a=lift[i];assert(a>=0);
            int k=old.run[a];assert(k>=0&&!used[a]++);
            assert(assigned[k]<0||assigned[k]==run[i]);assigned[k]=run[i];
        }
        if(indivisible)for(int j=0;j<int(old.run.size());j++)
            if(old.run[j]>=0&&assigned[old.run[j]]>=0)assert(used[j]);
    }
};
inline int audit(const Place& t,const Rim* rim=nullptr){
    auto& s=t.s;
    auto& g=s.g;auto& h=s.out;
    assert(g.sane()&&h.sane());
    Table a(g),o(h);
    vector<int> map(g.slots(),-1),st;
    vector<int> up[2];for(auto& y:up)y.resize(h.slots(),-1);
    vector<char> seen(g.slots());
    for(int j=0;j<g.size();j++)if(t.index[j]>=0){
        int x=a.start[IN][j];
        for(int i=0;i<g.e[j].w;i++){
            while(a.id[IN][x]!=j)++x;
            int y=h.base[t.index[j]]+i;
            map[x++]=y;
        }
    }
    int count[2][2]={},mass[2][2]={},total=0;
    vector<int> xref,word;
    if(rim){
        int sz=g.slots()+h.slots();
        xref.resize(sz,-1);word.resize(sz,-1);
        for(int x:{0,1})for(int y:{0,1})for(auto z:rim->part[x][y]){
            for(int k=0;k<z.k;k++){
                int u=z.x+k+(x?g.slots():0),v=z.y+k+(y?g.slots():0);
                assert(xref[u]<0);
                xref[u]=v;word[u]=z.word;
            }
        }
    }
    Bytes b,d;
    for(int i=0;i<g.slots();i++)if(map[i]>=0||a.id[IN][i]<0){
        int start=map[i],end=-1;
        int j=i,k=0;
        b.clear();d.clear();
        while(true){
            assert(!seen[j]++);++total;
            int e=a.id[OUT][j];
            if(e<0)break;
            if(start>=0||rim)t.w.spell(g.e[e].label,b,st);
            j=a.next[j];
            if(map[j]>=0){end=map[j];break;}
            ++k;
        }
        if(start>=0&&end<0)up[OUT][start]=j;
        if(start<0&&end>=0)up[IN][end]=i;
        ++count[start>=0][end>=0];
        mass[start>=0][end>=0]+=k;
        if(start>=0)assert(o.next[start]==end);
        if(end>=0)assert((o.id[IN][end]>=0)==(start>=0));
        if(start>=0&&end>=0){
            t.w.spell(h.e[o.id[OUT][start]].label,d,st);
            assert(b==d);
        }else if(rim){
            int u=start<0?i:g.slots()+start;
            int v=end<0?j:g.slots()+end;
            assert(xref[u]==v);
            t.w.spell(word[u],d,st);
            assert(b==d&&int(b.size())==t.w.len(word[u]));
        }
    }
    assert(total==g.slots()&&count[1][1]==s.b.cc&&count[1][0]==s.b.ct);
    assert(count[0][1]==s.b.tc&&count[0][0]==s.b.tt);
    if(!rim)for(int u:{0,1})for(int v:{0,1})assert(mass[u][v]==s.b.mass[u][v]);
    Interruptions old[]={Interruptions(a.id[OUT]),Interruptions(a.id[IN])};
    for(int side:{IN,OUT})Interruptions(o.id[side]).audit(old[side],up[side],!old[1-side].mass);
    return total;
}
}
