#pragma once
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <limits>
#include <numeric>
#include <vector>
#include <unordered_map>

namespace bank {
using std::vector;
using Word=vector<int>;
struct Slice {
    int id,p,len;
};
struct Store {
    vector<Word> tape;
    vector<Slice> map;
    int size()const{
        int n=0;for(auto& v:tape)n+=v.size();return n;
    }
    bool check(const vector<Word>& w)const{
        if(w.size()!=map.size())return false;
        for(int i=0;i<int(w.size());i++){
            auto x=map[i];if(x.len!=int(w[i].size()))return false;
            if(!x.len)continue;
            if(x.id<0||x.id>=int(tape.size()))return false;
            auto& t=tape[x.id];
            if(t.empty()||x.p<0||x.p>=int(t.size()))return false;
            for(int j=0;j<x.len;j++)if(w[i][j]!=t[(x.p+j)%t.size()])return false;
        }
        return true;
    }
    // Join all circular tapes into a flat array. Append the least
    // extra prefix of each periodic word needed by these offsets.
    Store linear()const{
        Store z;z.map=map;Word v;
        vector<int> off(tape.size()),need(tape.size());
        for(auto a:map)if(a.len)need[a.id]=std::max(need[a.id],a.p+a.len);
        for(int j=0;j<int(tape.size());j++){
            off[j]=v.size();
            for(int i=0;i<need[j];i++)v.push_back(tape[j][i%tape[j].size()]);
        }
        for(auto& a:z.map)if(a.len){a.p+=off[a.id];a.id=0;}
        if(!v.empty())z.tape.emplace_back(std::move(v));
        return z;
    }
};
struct Queue {
    int l=-1,r=-1;
    bool empty()const{return l<0;}
    void add(int x){assert(empty());l=r=x;}
    void append(const Queue& q,vector<int>& n){
        if(q.empty())return;
        if(empty())l=q.l;
        else n[r]=q.l;
        r=q.r;
    }
    int pop(const vector<int>& n){
        int i=l;l=n[l];if(l<0)r=-1;return i;
    }
};
struct Node {
    int up=-1,link=0,depth=0;
    int first=-1,bro=-1,key=0;
    int word=-1,end=0;
    Queue past,future;
};
struct Counts {
    int n=0,letters=0,nodes=0,fail=0,lookup=0;
    int retained=0,volume=0,links=0,cycles=0,zero=0,self=0;
};
struct Greedy {
    const vector<Word>& w;
    vector<Node> trie;
    vector<int> ids,bfs;
    std::unordered_map<uint64_t,int> step;
    Counts stats;
    Store bank;
    int get(int p,int x){
        ++stats.lookup;
        auto it=step.find((uint64_t(p)<<32)|uint32_t(x));
        return it==step.end()?-1:it->second;
    }
    void offer(int p,int word,int end){
        auto& z=trie[p];
        if(z.word<0||w[z.word].size()<w[word].size()){
            z.word=word;z.end=end;
        }
    }
    void insert(int i){
        int p=0;stats.letters+=w[i].size();
        for(int x:w[i]){
            int q=get(p,x);
            if(q<0){
                q=trie.size();trie.emplace_back();
                auto& z=trie[q];z.up=p;z.depth=trie[p].depth+1;z.key=x;
                z.bro=trie[p].first;trie[p].first=q;
                step[(uint64_t(p)<<32)|uint32_t(x)]=q;
            }
            p=q;offer(p,i,trie[p].depth);
        }
        ids.push_back(p);
    }
    void fail(){
        bfs.push_back(0);
        for(int k=0;k<int(bfs.size());k++){
            int p=bfs[k];
            for(int j=trie[p].first;j>=0;j=trie[j].bro){
                bfs.push_back(j);if(!p)continue;
                int u=trie[p].link,y=trie[j].key;
                for(;;){
                    int v=get(u,y);
                    if(v>=0){trie[j].link=v;break;}
                    if(!u)break;
                    u=trie[u].link;++stats.fail;
                }
            }
        }
        stats.nodes=trie.size();
        for(int k=stats.nodes-1;k>0;k--){
            auto& b=trie[bfs[k]];
            offer(b.link,b.word,b.end);
        }
    }
    vector<int> next,amount;
    void match(){
        int n=w.size();
        next.assign(n,-1);amount.resize(n);
        vector<int> past(n,-1),future(n,-1);
        for(int i=0;i<n;i++){
            if(!ids[i]||trie[ids[i]].word!=i)continue;
            auto& x=trie[ids[i]];
            x.past.add(i);x.future.add(i);
            ++stats.retained;stats.volume+=w[i].size();
        }
        for(int k=stats.nodes-1;k>=0;k--){
            auto& x=trie[bfs[k]];
            // Surviving complete words may not use their entire
            // length as a self overlap. Such a leaf has no other
            // descendant in either direction.
            if(!k||x.depth<int(w[x.word].size())){
                while(!x.past.empty()&&!x.future.empty()){
                    int i=x.past.pop(past),j=x.future.pop(future);
                    assert(next[i]<0&&x.depth<int(w[i].size())&&x.depth<int(w[j].size()));
                    next[i]=j;amount[i]=x.depth;++stats.links;
                    stats.self+=i==j;stats.zero+=!x.depth;
                }
            }
            if(k){
                trie[x.up].future.append(x.future,future);
                trie[x.link].past.append(x.past,past);
            }else assert(x.future.empty()&&x.past.empty());
        }
        assert(stats.links==stats.retained);
    }
    void assemble(){
        int n=w.size();bank.map.resize(n,{-1,0,0});
        for(int i=0;i<n;i++)if(next[i]>=0&&bank.map[i].id<0){
            int s=i,id=bank.tape.size();
            Word out;
            do{
                assert(bank.map[s].id<0&&next[s]>=0);
                bank.map[s]={id,int(out.size()),int(w[s].size())};
                out.insert(out.end(),w[s].begin(),w[s].end()-amount[s]);
                s=next[s];
            }while(s!=i);
            bank.tape.emplace_back(std::move(out));++stats.cycles;
        }
        for(int i=0;i<n;i++)if(ids[i]&&next[i]<0){
            auto v=trie[ids[i]];
            auto b=bank.map[v.word];
            int n=bank.tape[b.id].size();
            bank.map[i]={b.id,(b.p+v.end-v.depth)%n,v.depth};
        }
    }
    explicit Greedy(const vector<Word>& words):w(words),trie(1){
        stats.n=w.size();
        for(int i=0;i<stats.n;i++)insert(i);
        fail();match();assemble();
    }
};
}
