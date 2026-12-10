// Cold optimal traffic for a fixed post-pass trace, even granting bypass.
// Source, inverse, labels and rewritten edges are disjoint, aligned u32 arrays.
#define main previous_main
#include "lane_reuse.cpp"
#undef main
#include <set>
using namespace std;
using V=vector<int>;
struct Reads {
    const V& v;
    int base;
    V& tape;
    int operator[](int x)const {tape.push_back(base+x/16);return v.at(x);}
};
struct Observed {int m; Reads f,g;};
#include "observed.inc"

// At the end of a reference keep at most cap finite next uses. A missed
// current line can bypass. An evicted farthest next use cannot be needed
// before any of the retained ones. The set stores times, not line IDs.
int optimum(const V& tape,int lines,int cap) {
    int n=tape.size(),fills=0;
    V next(n),last(lines,n);
    for(int i=n;i--;) {
        next[i]=last.at(tape[i]);last[tape[i]]=i;
    }
    set<int> due;
    for(int i=0;i<n;++i) {
        if(!due.empty() && *due.begin()==i) due.erase(due.begin());
        else ++fills;
        if(next[i]==n)continue;
        if(int(due.size())==cap) {
            auto far=prev(due.end());
            if(*far<next[i])continue;
            due.erase(far);
        }
        due.insert(next[i]);
    }
    assert(due.empty());
    return fills;
}
// Independent exhaustive optimal replacement on short traces, including bypass.
int brute(const V& t,int cap,int i,int state) {
    if(i==int(t.size()))return 0;
    int bit=1<<t[i];
    if(state&bit)return brute(t,cap,i+1,state);
    if(__builtin_popcount(unsigned(state))<cap)return 1+brute(t,cap,i+1,state|bit);
    int best=brute(t,cap,i+1,state);
    for(int mask=state;mask;mask&=mask-1)
        best=min(best,brute(t,cap,i+1,(state^(mask&-mask))|bit));
    return 1+best;
}
int main(int argc,char**argv) {
    for(int w=0;w<16384;++w) {
        V t;
        for(int j=0;j<7;++j)t.push_back((w>>(2*j))&3);
        for(int k=1;k<=3;++k)assert(optimum(t,4,k)==brute(t,k,0,0));
    }
    int blocks=0;
    cout<<"block,crc,m,lines,scratch,probes,optimal,lru\n";
    for(int i=1;i<argc;++i) {
        ifstream src(argv[i],ios::binary);assert(src);
        vector<Byte> data((istreambuf_iterator<char>(src)),{});
        Reader in{data,0};uint64_t win=0;
        while(in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL)continue;
            Column c;
            try {c=unpack(in);}catch(Incomplete&){break;}
            win=0;if(c.n<65536)continue;
            checked_bytes(c);Graph g(c);++blocks;
            int m=g.m,lines=(m+15)/16;
            V tape,inv(m);
            tape.reserve(15*m);
            for(int x=0;x<m;++x) {
                tape.push_back(x/16);
                tape.push_back(lines+g.f[x]/16);
                inv[g.f[x]]=x;
            }
            Observed q{m,{g.f,0,tape},{inv,lines,tape}};
            Map phi(q,8,true,tape,2*lines);
            int probes=phi.probes+phi.backfill;
            assert(int(tape.size())==3*m+probes);
            for(int x=0;x<m;++x) {
                tape.push_back(x/16);
                tape.push_back(2*lines+x/16);
                tape.push_back(2*lines+g.f[x]/16);
                tape.push_back(3*lines+phi.addr[x]/16);
            }
            FourWay lru;
            int miss=0;for(int x:tape)miss+=lru.miss(x);
            cout<<blocks<<','<<c.crc<<','<<m<<','<<lines<<','<<(m/2+15)/16<<','
                <<probes<<','<<optimum(tape,4*lines,4096)<<','<<miss<<'\n';
        }
    }
    return !blocks;
}
