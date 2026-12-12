#pragma once
#include "clock_tiles.hpp"
namespace receipt {
using namespace cone;
struct Prefix {
    int shape=0, bit=-1, lo=0, height=0, depth=0, weight=0;
    int child[2]={-1,-1};
    array<int,8> by{};
};
// Leaves represented as -2-i in lexicographic order, -1 stop.
struct Ceiling {
    int h,root=-1;
    V live;
    vector<Prefix> t;
    int first[8]{}, tails[8]{}, size=1;
    int control[2]{}, compact[2]{}, single[2]{}, singleton[2]{};
    int colors=0, needed=0, global=0;
    vector<V> sizes[2], both;
    int n[21]{};
    int create(int d,int bit) {
        t.emplace_back();
        t.back().bit=bit;t.back().depth=d;
        return int(t.size())-1;
    }
    void insert(int d,int x,int sym){
        int v=root;
        for(int k=d-1;k>0;k--){
            int b=(x>>k)&1;
            if(t[v].child[b]<0){
                int y=create(d-k,b);
                t[v].child[b]=y;
            }
            v=t[v].child[b];
        }
        assert(t[v].child[x&1]==-1);
        t[v].child[x&1]=-2-int(live.size());
        live.push_back(sym); n[d]++;
    }
    Ceiling(const Table &book,int ceiling):h(ceiling){
        int m=int(book.lengths.size())-1;
        root=create(0,-1);
        for(int d=1;d<=h;d++)for(int k=0;k<m;k++)
            if(book.lengths[k]==d)insert(d,book.codes[k],k);
        if(live.empty()){root=-1;return;}
        vector<pair<int,int>> known;
        for(int i=int(t.size())-1;i>=0;i--){
            Prefix &v=t[i];
            int marks[2];
            v.lo=300;
            for(int b=0;b<2;b++){
                int q=v.child[b];
                if(q==-1){marks[b]=-1;continue;}
                if(q<0){
                    v.lo=min(v.lo,-2-q);
                    v.height=max(v.height,1);
                    v.weight++;
                    for(int d=1;d<=7;d++)v.by[d]++;
                    marks[b]=0;
                }else{
                    v.lo=min(v.lo,t[q].lo);
                    v.height=max(v.height,t[q].height+1);
                    v.weight+=t[q].weight;
                    for(int d=1;d<=7;d++)v.by[d]+=t[q].by[d-1];
                    marks[b]=t[q].shape;
                }
            }
            pair<int,int> key(marks[0],marks[1]);
            int id=find(known.begin(),known.end(),key)-known.begin();
            if(id==int(known.size()))known.push_back(key);
            v.shape=id+1;
            for(int w=1;w<=7;w++) first[w]=max(first[w],v.by[w]);
        }
        int z=t.size()+known.size()+2;
        sizes[0].resize(z);sizes[1].resize(z);both.resize(z);
        vector<bool> occ[2]={vector<bool>(z),vector<bool>(z)};
        for(int i=0;i<int(t.size());i++){
            auto &v=t[i];
            int k=v.height>7 ? int(known.size())+i+1:v.shape;
            both[k].push_back(i);
            for(int a=0;a<2;a++)if(v.bit==-1||v.bit==a){
                single[a]++;
                singleton[a]+=v.height>7;
                occ[a][v.shape]=true;
                sizes[a][k].push_back(i);
            }
        }
        for(int a=0;a<2;a++){
            control[a]=count(occ[a].begin(),occ[a].end(),true);
            for(auto &v:sizes[a])compact[a]+=(v.size()+7)/8;
        }
        for(auto &v:both) {
            colors+=!v.empty();
            global+=(v.size()+7)/8;
        }
        needed=max(compact[0],compact[1]);
        // First ordinal j may be followed by every tuple of total bit
        // length <= 7 minus its shortest relative depth, including empty.
        for(int w=0;w<=7;w++){
            tails[w]=1;
            for(int a=1;a<=w;a++)tails[w]+=n[a]*tails[w-a];
        }
        for(int i=1;i<=7;i++)size+=(first[i]-first[i-1])*tails[7-i];
        assert(t[root].weight==(int)live.size());
    }
    int mask()const{return max(control[0],control[1]);}
    int raw()const{return max(single[0],single[1]);}
    int choose(int method)const{
        if(root<0)return 0;
        if(method==0)return mask()<=16;
        if(size>256)return 0;
        if(method==1)return needed<=16;
        if(method==2)return global<=16;
        if(method==3)return raw()<=16;
        if(method==4)return needed<=16 && size<=128;
        return 0;
    }
};
} // namespace receipt
