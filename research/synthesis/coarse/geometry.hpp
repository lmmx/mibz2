#pragma once
#include "../couples/geometry.hpp"
#include <map>
#include <random>
namespace coarse {
using namespace adjacent;
using L=long long;
using V=vector<int>;
using W=uint64_t;
struct Split {
    int kind;int operator()(int a)const{
        bool d=a>='0'&&a<='9',f=a>='a'&&a<='f',h=a>='A'&&a<='F';
        if(kind==0)return 0;
        if(d||(kind==2&&(f||h)))return '0';
        if(kind==3){
            if(a>='A'&&a<='Z')return 'A';
            if(a>='a'&&a<='z')return 'a';
        }
        return a;
    }
    // Active class. Others are singletons and necessarily known.
    bool test(int c)const{return !kind||c=='0'||(kind==3&&(c=='A'||c=='a'));}
};
// A tile is an ordered list of retained positions. Only its inventory
// and the ordered list are given. The letter order is tested separately.
struct Part {int a,t,n;};
struct Tile {int pos,n,first,last,group;};
struct Model{
    vector<Tile> cells;
    vector<Part> parts;
    V x,cell,dest,word,atom,run;
    std::array<int,256> base{};
    int m=0;
    explicit Model(const Column&c,const Data&d,Split f,int cap){
        m=d.m;assert(c.n==d.n&&c.primary==d.p);
        cell.resize(m);dest.reserve(m);word.reserve(m);atom.reserve(m);run.reserve(m);
        for(int a:d.letters)base[a]++;
        std::exclusive_scan(base.begin(),base.end(),base.begin(),0);
        // Provisional tile IDs at the observed cut boundaries. The actual
        // assignment is used only to count letters, not in the evaluator.
        std::array<int,256> cur;cur.fill(-1);int k=0;
        auto push=[&](int a,int n){
            int g=f(a);auto&id=cur[g];
            while(n){
                if(id<0||cells[id].n==cap){
                    id=cells.size();cells.push_back({0,0,0,0,g});
                }
                auto&v=cells[id];int z=std::min(n,cap-v.n);
                for(int j=0;j<z;++j){assert(d.letters[k]==a);cell[k++]=id;}
                n-=z;v.n+=z;
            }
        };
        for(auto r:c.runs){
            int a=r.symbol,g=f(a);
            if(r.len<=16){push(a,r.len);continue;}
            if(r.source<=c.primary&&c.primary<r.source+r.len){
                if(r.source<c.primary)cur[g]=-1;
                push(a,1);
                if(c.primary+1<r.source+r.len)cur[g]=-1;
            }else cur[g]=-1;
        }
        assert(k==m);
        x.resize(m);int off=0;
        for(auto&v:cells){v.pos=off;v.first=off;off+=v.n;}
        for(int i=0;i<m;++i)x[cells[cell[i]].first++]=i;
        auto p=base;
        std::array<int,256> count{};int keys[256];
        for(auto&v:cells){
            int z=0;
            for(int j=0;j<v.n;++j){
                int a=d.letters[x[v.pos+j]];
                if(!count[a]++)keys[z++]=a;
            }
            std::sort(keys,keys+z);
            v.first=parts.size();
            for(int j=0;j<z;++j){
                int a=keys[j];
                parts.push_back({a,p[a],count[a]});p[a]+=count[a];count[a]=0;
            }
            v.last=parts.size();
        }
        // The token seen without its distinguishing letter is the
        // entire nonterminal spelling and the class of its terminal.
        std::map<Bytes,int> key;
        V code(d.dict.size());
        k=0;
        for(auto b:d.bands){
            auto &id=code.at(b.code);
            if(!id){
                auto v=d.dict.at(b.code);assert(v.size());v.back()=f(v.back());
                id=key.try_emplace(v,int(key.size())+1).first->second;
                assert(id<65536);
            }
            for(int s=b.source;k<b.end;s++,k++){
                dest.push_back(s);word.push_back(b.code);
                atom.push_back(id);run.push_back(b.end);
            }
        }
        assert(k==m);
        V seen(m);
        for(int s:dest){assert(s>=0&&s<m&&!seen[s]);seen[s]++;}
        for(auto z:parts)for(int j=0;j<z.n;++j)assert(d.dict[word[z.t+j]].back()==z.a);
    }
    V actual(const Bytes& letters)const{
        auto p=base;V q;
        for(int a:letters)q.push_back(p[a]++);
        return q;
    }
    Bytes rearrange(std::mt19937&g)const{
        Bytes out(m),temp;
        for(auto v:cells){
            temp.clear();
            for(int l=v.first;l<v.last;++l)temp.insert(temp.end(),parts[l].n,Byte(parts[l].a));
            std::shuffle(temp.begin(),temp.end(),g);
            for(int j=0;j<v.n;++j)out[x[v.pos+j]]=temp[j];
        }
        return out;
    }
};
// Longest active interval for each of the two most persistent DISTINCT
// values. Zero is itself an observable unknown for propagated contexts.
struct State {
    int r=0,t=0;
    W a=0,b=0;
    void add(int end,W x){
        if(!end)return;
        if(r&&x==a){r=std::max(r,end);return;}
        if(end>r){t=r;b=a;r=end;a=x;}
        else if(end>t){t=end;b=x;}
    }
    W at(int i)const{assert(r>i);return t>i?0:a;}
};
// Returns the observed value at every S position, zero for unknown.
// The callback emits value and count of consecutive identical values.
template<class F>
L sweep(const Model&q,F value,vector<W>&res){
    res.assign(q.m,0);
    vector<State> v;
    L nr=0;
    for(auto u:q.cells){
        v.assign(u.n,{});State a{};
        for(int j=u.first;j<u.last;++j){
            auto z=q.parts[j];
            for(int k=0;k<z.n;){
                auto [h,len]=value(z.t+k);
                assert(len>0);
                int last=std::min(z.n,k+len);
                v[k].add(last+u.n-z.n,h);
                k=last;++nr;
            }
        }
        for(int j=0;j<u.n;++j){
            auto b=v[j];a.add(b.r,b.a);a.add(b.t,b.b);
            res[q.x[u.pos+j]]=a.at(j);
        }
    }
    return nr;
}
}
