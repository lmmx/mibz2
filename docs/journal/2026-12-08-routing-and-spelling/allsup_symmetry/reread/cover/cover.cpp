// Consume stock/export.py files. Use little-endian x86, 16 Open anchors and four lanes.
// Both decodes follow the same issue order. Tag installation and restoration included.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iostream>
#include <iterator>
#include <string>
#include <vector>
using namespace std;
using U=uint32_t;
using H=uint16_t;
constexpr U tag=1u<<31;
struct Cache {
    array<array<int,4>,1024> lru;
    int fills=0;
    Cache() {for(auto& a:lru)a.fill(-1);}
    bool touch(int line) {
        auto& a=lru[line%1024];
        auto it=find(a.begin(),a.end(),line);
        bool miss=it==a.end();
        if(miss){++fills;--it;}
        move_backward(a.begin(),it,it+1);
        a[0]=line;
        return miss;
    }
};
struct Group { H lo[7], hi; };
// Only the encoder knows logical rank. The reader consumes direct 16-bit slot addresses.
static int slot(int rank){return rank+rank/7;}
struct Builder {
    struct Tail {array<U,7> value; int count;};
    int m,groups,raw=0,mixed=0,fragments=0,completed=0,peak=0;
    vector<Group> data;
    vector<U> extra;
    vector<H> index;
    vector<Tail> tails;
    vector<int> spare;
    Builder(int n):m(n),groups((m+6)/7),data(groups),index(groups){}
    int width(int g)const {return min(7,m-7*g);}
    void put(int group,const array<U,7>& vals) {
        auto& target=data[group];
        int n=width(group),best=0;
        // Fast path for equal quotient, tie-break otherwise by smallest source rank.
        H h=H(vals[0]>>15);
        int same=0;
        for(int j=0;j<n;++j) same+=h==H(vals[j]>>15);
        if(same==n)best=n;
        else for(int j=0;j<n;++j) {
            int votes=0;
            for(int k=0;k<n;++k) votes+=H(vals[j]>>15)==H(vals[k]>>15);
            if(votes>best) {best=votes;h=H(vals[j]>>15);}
        }
        target.hi=h; raw+=n-best;
        for(int j=0;j<n;++j) {
            U e=vals[j];
            if((e>>15)==h)target.lo[j]=e&32767;
            else {
                assert(extra.size()<32768);
                target.lo[j]=H(32768+extra.size());extra.push_back(e&~tag);
            }
        }
        ++completed;
    }
    // Emit any disjoint piece [lo,hi) of a wiring span. A complete group never
    // touches the index. A straddler gets a pending ID until the final piece.
    void span(int lo,int hi,const vector<U>& inputs) {
        while(lo<hi){
            int g=lo/7, start=7*g, n=width(g), end=min(hi,start+n);
            if(lo==start && end==start+n) {
                array<U,7> value{};
                copy(inputs.begin()+lo,inputs.begin()+end,value.begin());
                put(g,value);
            } else {
                ++fragments;
                if(!index[g]) {
                    ++mixed;
                    int j;
                    if(spare.empty()){ j=tails.size();tails.push_back({}); }
                    else {j=spare.back();spare.pop_back();}
                    assert(j<65535);
                    peak=max(peak,int(tails.size()-spare.size()));
                    index[g]=j+1;tails[j].count=0;
                }
                int j=index[g]-1;auto& a=tails[j];
                copy(inputs.begin()+lo,inputs.begin()+end,a.value.begin()+lo-start);
                a.count+=end-lo;
                if(a.count==n) { put(g,a.value);spare.push_back(j); }
            }
            lo=end;
        }
    }
};
static_assert(sizeof(Group)==16);
int readint(ifstream& src){int x;src.read((char*)&x,4);assert(src);return x;}
void run(string dir,int b) {
    ifstream src(dir+"/"+to_string(b)+".bin",ios::binary);
    int m=readint(src),root=readint(src),codes=readint(src),bits=0;
    while((1<<bits)<m)++bits;
    U mask=(1u<<bits)-1;
    vector<U> edge(m);
    for(U& a:edge) {
        U x=readint(src),c=readint(src);
        assert(x<U(m)&&c<U(codes)&&c<(tag>>bits));
        a=x+(c<<bits);
    }
    vector<string> dict(codes);
    for(auto& s:dict){int k=readint(src);s.resize(k);src.read(s.data(),k);assert(src);}
    array<int,16> anchor;
    vector<int> special(m);
    for(int j=0;j<16;++j)special[anchor[j]=(root+j*m/16)%m]=1;
    int sh=0;
    while((1<<sh)<=slot(m-1))++sh;
    assert(codes<=(1<<(31-sh)));
    vector<U> encoded(m);
    for(int x=0;x<m;++x) encoded[x]=slot(edge[x]&mask)|((edge[x]>>bits)<<sh)|(special[x]?tag:0);
    Builder build(m);
    // The dump has no band IDs. Reverse maximal equal-code runs to stress out-of-order arrival.
    for(int hi=m;hi>0;) {
        int lo=hi-1;
        while(lo>0 && (edge[lo-1]>>bits)==(edge[hi-1]>>bits))--lo;
        build.span(lo,hi,encoded);hi=lo;
    }
    assert(build.completed==build.groups && build.tails.size()==build.spare.size());
    const auto& group=build.data;
    auto& extra=build.extra;
    int raw=build.raw;
    int lines=int(group.size()+3)/4;
    Cache base,model;
    int extra_fills=0,extra_loads=0,issues=0;
    auto toggle=[&](int x){
        int y=slot(x);int j=group[y>>3].lo[y&7]-32768;assert(j>=0);
        base.touch(x/16);edge[x]^=tag;
        model.touch(x/28);extra_fills+=model.touch(lines+j/16);extra[j]^=tag;
    };
    auto issue=[&](int y){
        int x=y-(y>>3);
        ++issues;base.touch(x/16);model.touch(x/28);
        auto& g=group[y>>3];U l=g.lo[y&7],e;
        if(l<32768)e=(U(g.hi)<<15)|l;
        else {int j=int(l-32768);++extra_loads;
              extra_fills+=model.touch(lines+j/16);e=extra.at(j);}
        assert((e&~tag)==(encoded[x]&~tag) && (e&tag)==(edge[x]&tag)); return e;
    };
    for(int x:anchor)toggle(x);
    for(int& x:anchor)x=slot(x);
    int next=0,done=0;
    array<string,16> slab;
    array<int,16> end;
    struct Lane {int x,j;};
    auto hit=[&](Lane l){
        if(!(issue(l.x)&tag))return false;
        end[l.j]=find(anchor.begin(),anchor.end(),l.x)-anchor.begin();
        return true;
    };
    auto emit=[&](Lane& l,U e){
        slab[l.j]+=dict.at(e>>sh);l.x=e&((1u<<sh)-1);++done;
    };
    auto start=[&](Lane& l){
        while(next<16){
            l.j=next++;emit(l,issue(anchor[l.j])&~tag);
            if(!hit(l))return true;
        }
        return false;
    };
    vector<Lane> v;
    for(int t=0;t<4;++t){Lane l{};if(start(l))v.push_back(l);}
    while(!v.empty()){
        int k=v.size();U e[4];bool stop=false;
        for(int j=0;j<k;++j){
            e[j]=issue(v[j].x);stop|=e[j]>>31;
            if(m-done<k && stop)break;
        }
        if(!stop){assert(m-done>=k);for(int j=0;j<k;++j)emit(v[j],e[j]);}
        else for(size_t j=0;j<v.size();) {
            if(hit(v[j])&&!start(v[j])){v[j]=v.back();v.pop_back();}
            else ++j;
        }
    }
    assert(done==m);
    for(int y:anchor)toggle(y-(y>>3));
    int j=0;string out;
    do{out+=slab[j];j=end[j];}while(j);
    string ref;
    int x=root;
    for(int z=0;z<m;++z){U e=edge[x];ref+=dict[e>>bits];x=e&mask;}
    assert(x==root && ref==out);
    cout<<b<<','<<m<<','<<issues<<','<<raw<<','<<extra.size()<<','<<extra_loads<<','<<4*m<<','
        <<lines*64+4*extra.size()<<','<<base.fills<<','<<model.fills<<','<<extra_fills<<','<<build.mixed<<','<<build.fragments<<','<<build.peak<<','<<2*group.size()<<'\n';
}
int main(int argc,char** argv){
    assert(argc==2);
    cout<<"block,m,issues,min_exceptions,escapes,escape_reads,base_bytes,cover_bytes,base_fills,cover_fills,escape_fills,mixed,fragments,peak,index_bytes\n";
    for(int b:{0,2,85,143,207,210})run(argv[1],b);
}
