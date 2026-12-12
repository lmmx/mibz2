#pragma once
#include "tile.hpp"
namespace slicer {
struct Init {
    vector<int> first;
    explicit Init(const vector<Wire>& w,bool group){
        for(int i=0;i<int(w.size());i++)
            if(!i||!group||w[i].a!=w[i-1].a)first.push_back(i);
        first.push_back(w.size());
    }
    void build(Tile& t,const vector<Wire>& w,int n,int absorb=0)const{
        int k=int(first.size())-1;
        vector<int> index;
        for(int i=0;i<k;i++)index.push_back(t.create(w[first[i]].a+1));
        for(int s:{0,1}){
            auto pos=[&](int i){return s?w[i].l:w[i].f;};
            if(!s)std::sort(index.begin(),index.end(),[&](int i,int j){return pos(first[i])<pos(first[j]);});
            else std::iota(index.begin(),index.end(),0);
            int x=0,holes=0;
            auto gap=[&](int width,int to){
                if(!width)return;
                ++t.b.initial;
                if(to<0){
                    to=t.create(0);t.cell[to].q[s].add(width,holes);t.insert(s,t.tail[s],to);
                }else t.cell[to].q[s].add(width,holes);
                holes+=width;x+=width;
            };
            for(int a:index){
                for(int i=first[a];i<first[a+1];i++){
                    assert(pos(i)>=x);
                    int q=i>first[a]||absorb==1?a:absorb==2?t.tail[s]:-1;
                    gap(pos(i)-x,q);
                    t.cell[a].q[s].add(w[i].w);x+=w[i].w;
                }
                t.insert(s,t.tail[s],a);
            }
            gap(n-x,absorb?t.tail[s]:-1);
        }
        t.b.init=t.cell.size();
    }
};
struct Read {
    const Section& s;
    const Tile& t;
    vector<int> table;
    int area=0;
    Read(const Section& x,const Tile& y):s(x),t(y),table(s.queue.size(),-1){
        for(int j=0;j<int(t.paths.size());j++){
            auto v=t.paths[j];
            assert(v.len>=0&&v.len<=900000);
            for(int k=0;k<v.w;k++){
                assert(table.at(v.src+k)==-1);table[v.src+k]=j;
            }
            area+=v.w*(1+int(v.len));
        }
        assert(t.b.total==int(table.size()));
    }
    void audit(const Column& c)const{
        Dense d(c);
        vector<int> key(c.n,-1),map;
        for(auto a:s.w)for(int j=0;j<a.w;j++)key[a.l+j]=-2;
        for(int j=0;j<c.n;j++)if(key[j]==-1){key[j]=map.size();map.push_back(j);}
        assert(map.size()==table.size()&&map[s.root]==c.primary&&area==c.n);
        vector<Words::Task> work;
        for(auto h:t.paths){
            Bytes b;t.book.slice(h.word,h.l,h.len,work,[&](int a){b.push_back(a);});
            assert(int(b.size())==h.len);
            for(int l=0;l<h.w;l++){
                int x=map[h.src+l];
                for(int a:b){assert(d.f[x]==a);x=d.psi[x];assert(key[x]==-2);}
                assert(d.f[x]==s.terminal[h.dst+l]);
                x=d.psi[x];assert(key[x]==s.queue[h.dst+l]);
            }
        }
    }
    std::optional<Bytes> emit(int n)const{
        if(area!=n)return {};
        vector<Words::Task> work;
        Bytes b;
        int at=s.root,total=0,last=-1,k=0;
        auto add=[&](int c){
            ++total;
            if(k==4){b.insert(b.end(),c,Byte(last));k=0;last=-1;}
            else{k=last==c?k+1:1;b.push_back(c);last=c;}
        };
        for(int i=0;i<int(table.size());i++){
            if(i&&at==s.root)return {};
            auto p=t.paths.at(table[at]);
            t.book.slice(p.word,p.l,p.len,work,add);
            int z=p.dst+at-p.src;
            add(s.terminal[z]);at=s.queue[z];
        }
        if(total!=n||at!=s.root||k==4)return {};
        return b;
    }
};
}
