// Test conjugating a wired permutation by its local window minima.
// Trusted little-endian stock/export.py dumps of single cycles, C++17.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <numeric>
#include <string>
#include <vector>
using namespace std;
using V=vector<int>;
using U=uint32_t;
struct Graph {
    int m,p;
    V f,g,h;
    vector<string> words;
    string expected;
    Graph(string file) {
        ifstream src(file,ios::binary);
        auto I=[&](){U v;src.read((char*)&v,4);assert(src);return int(v);};
        m=I(); p=I();int codes=I();
        f.resize(m);g.resize(m,-1);h.resize(m);
        for(int i=0;i<m;i++){
            f[i]=I();h[i]=I();
            assert(g.at(f[i])==-1);g[f[i]]=i;
        }
        for(int i=0;i<codes;i++){
            string w(I(),0);src.read(w.data(),w.size());assert(src);words.push_back(w);
        }
        int x=p;
        for(int i=0;i<m;i++){
            assert(!i || x!=p);expected+=words.at(h.at(x));x=f[x];
        }
        assert(x==p);
    }
};
// Source schedule in lanes.rs, including scalar launches, hit checks,
// rejected groups, final any() and setting/restoring anchor tags.
struct Tape {
    V read,emits;
    int batches=0,controls=0;
    explicit Tape(const Graph& q) {
        V marked(q.m),anchor(16),busy;
        for(int j=0;j<16;j++){
            int x=(q.p+q.m*j/16)%q.m;anchor[j]=x;
            marked[x]=1;read.push_back(x);
        }
        int next=0;
        auto hit=[&](int x){read.push_back(x);++controls;return marked[x];};
        auto launch=[&](int& y){
            while(next<16){
                int x=anchor[next++];++batches;
                read.push_back(x);emits.push_back(x);y=q.f[x];
                if(!hit(y))return true;
            }
            return false;
        };
        for(int i=0;i<4;i++){int x;if(launch(x))busy.push_back(x);}
        while(!busy.empty()){
            int stop=0;
            if(q.m-emits.size()<busy.size()){
                for(int x:busy)if(hit(x)){stop=1;break;}
                assert(stop);
            } else {
                for(int x:busy){read.push_back(x);stop|=marked[x];}
                controls+=stop;
            }
            if(stop){
                for(size_t i=0;i<busy.size();){
                    if(hit(busy[i])&&!launch(busy[i])){busy[i]=busy.back();busy.pop_back();}
                    else ++i;
                }
            } else {
                ++batches;
                for(int& x:busy){emits.push_back(x);x=q.f[x];}
            }
        }
        assert(int(emits.size())==q.m);
        for(int a:anchor)read.push_back(a);
    }
};
struct Map {
    V addr;
    int slots,probes=0,backfill=0;
    Map(const Graph& q,int d,bool dense):addr(q.m,-1),slots(dense?q.m:d*q.m) {
        if(d==1){iota(addr.begin(),addr.end(),0);return;}
        int count=0;
        for(int a=0;a<q.m;a++){
            int l=1,r=1,y=a;
            // Visit both neighbours up to d-1 hops or the first smaller.
            for(;l<d;l++){y=q.g[y];++probes;if(y<a)break;}
            y=a;
            for(;r<d;r++){y=q.f[y];++probes;if(y<a)break;}
            if(d-r>=l)continue;
            int x=a;
            for(int j=0;j<l;j++){
                if(j){x=q.g[x];++backfill;}
                if(j<d-r)continue;
                assert(addr[x]==-1);
                addr[x]=dense?count:a*d+j;
                ++count;
            }
        }
        assert(count==q.m);
        // Independent direct window key. The key increases with assigned address.
        V key(slots,-1);
        for(int x=0;x<q.m;x++){
            int a=x,j=0,y=x;
            for(int i=1;i<d;i++){y=q.f[y];if(y<a){a=y;j=i;}}
            int k=a*d+j;
            assert(key.at(addr[x])==-1);
            key[addr[x]]=k;
            if(!dense)assert(addr[x]==k);
        }
        int last=-1;
        for(int k:key)if(k!=-1){assert(k>last);last=k;}
    }
};
struct Cache {
    array<array<int,4>,1024> set;
    int misses=0;
    Cache(){for(auto& a:set)a.fill(-1);}
    void read(int b) {
        auto& a=set[b%1024];
        int i=0;
        for(;i<4 && a[i]!=b;i++){}
        if(i==4){++misses;i=3;}
        for(;i>0;i--)a[i]=a[i-1];
        a[0]=b;
    }
};
void trial(int id,const Graph& q,const Tape& t,int d,bool dense) {
    Map b(q,d,dense);
    auto& a=b.addr;
    int bits=0;while((1<<bits)<b.slots)bits++;
    unsigned mask=(1u<<bits)-1;
    vector<U> packed(b.slots);
    int peak=0;
    for(int i=0;i<q.m;i++){
        peak=max(peak,q.h[i]);
        packed[a[i]]=U(q.h[i])<<bits|U(a[q.f[i]]);
    }
    int used=bits;for(int c=peak;c;c>>=1)++used;
    // If the actual graph does not fit in 32 bits, check the wide conjugate.
    V f(b.slots),h(b.slots);
    for(int i=0;i<q.m;i++){f[a[i]]=a[q.f[i]];h[a[i]]=q.h[i];}
    int x=a[q.p],same=0;
    string out;
    for(int i=0;i<q.m;i++){
        if(used<=32)assert((packed[x]&mask)==U(f[x]) && int(packed[x]>>bits)==h[x]);
        out+=q.words[h[x]];
        same+=x/16==f[x]/16;x=f[x];
    }
    assert(x==a[q.p] && out==q.expected);
    Cache l2;
    V seen((b.slots+15)/16);
    int unique=0;
    for(int i:t.read){
        int line=a[i]/16;
        if(!seen[line]++)++unique;
        l2.read(line);
    }
    cout<<id<<','<<d<<','<<dense<<','<<q.m<<','<<b.slots<<','<<used<<','<<same
        <<','<<b.probes<<','<<b.backfill<<','<<t.batches<<','<<t.controls
        <<','<<t.read.size()<<','<<unique<<','<<l2.misses<<','<<l2.misses-unique<<'\n';
}
int main(int argc,char**argv){
    assert(argc==2);
    cout<<"block,d,compact,m,slots,payload_bits,same_line,neighbour_reads,assign_reads,batches,controls,issues,distinct,fills,refills\n";
    for(int id:{0,2,85,143,207,210}){
        Graph q(string(argv[1])+"/"+to_string(id)+".bin");
        Tape t(q);
        for(int d:{1,2,3,4,8,16,32,64}){
            trial(id,q,t,d,true);
            if(d>1 && d<=8)trial(id,q,t,d,false);
        }
    }
}
