// Construct an ordinal graph directly from retained byte labels and bands.
// Dense f, decoded bytes and coordinates are used solely by independent checks.
#define SCALE_LIBRARY
#include "ordinal_scale.cpp"
#include <algorithm>
using namespace std;
inline bool selected(int a) { return a<128 && (a&32); }
inline int six(int a){return (a&31)|((a>>1)&32);}
inline int letter(int c){return (c&31)|32|((c&32)<<1);}
void test(int block,const Column& c,const Graph& orig,int expected,int mode) {
    int m=orig.m;
    Graph g=orig;
    int bits=1;while((1<<bits)<m)++bits;
    int cap=1<<(31-bits),base=2048;
    assert(int(orig.dict.entries.size())<=base && base+4096<=cap);
    vector<int> label;
    array<int,257> start{},seen{};
    for(auto r:c.runs)for(int i=0;i<r.len;i++)if(r.len<=16||r.source+i==c.primary) {
        label.push_back(r.symbol);start[r.symbol+1]++;
    }
    assert(int(label.size())==m);
    for(int a=0;a<256;a++)start[a+1]+=start[a];
    seen=start;
    struct Band {int lo,n,i,h,b;};
    vector<Band> bands;
    int k=0;
    for(auto [x,n,h]:orig.dict.spans) {
        int b=orig.dict.entries[h].bytes.back();
        assert(k>=start[b] && k+n<=start[b+1]);
        bands.push_back({x,n,k,h,b});k+=n;
    }
    assert(k==m);
    FourWay wire;
    int stores=0,fetch=0,dropped=0,down=0,full=0,none=0,mixed=0,lookups=0;
    vector<int> perm(m),to(m,-1),code(m,-1),tag(m,-1),kill(m);
    if(!mode) {
        for(auto [lo,n,h]:orig.dict.spans)for(int y=lo;y<lo+n;y++)stores+=wire.miss(y/16);
    } else {
        if(mode>=2) {
            g.dict.entries.resize(base+4096);
            for(int u=0;u<4096;u++)g.dict.entries[base+u]={-1,{Byte(letter(u>>6)),Byte(letter(u&63))}};
        }
        int cursor=0;
        vector<uint32_t> slot(m); // packed words built inside the sweep
        int mask=(1<<bits)-1;
        for(int band:orig.dict.by_bottom) {
            auto [lo,n,begin,h,b]=bands[band];
            assert(lo==cursor);
            int ready_count=0;
            for(int y=lo;y<lo+n;y++) {
                int i=begin+y-lo,a=label[y],j=seen[a],e=i,v=h;
                bool ready=i<seen[b];
                if(ready) {assert(ready_count==y-lo);++ready_count;down++;}
                assert(ready==(orig.f[y]<y));
                if(ready && mode==2 && selected(h)) {
                    ++lookups;
                    fetch+=wire.miss(i/16);
                    assert(code[i]>=0);
                    uint32_t word=slot[i];
                    if(selected(word>>bits)) { // bit 31 on for anchors forces rejection
                        e=word&mask;v=base+(six(h)<<6)+six(word>>bits);
                        ++dropped;assert(!kill[i]);kill[i]=1;
                    }
                }
                assert(to[j]==-1);
                stores+=wire.miss(j/16);
                slot[j]=uint32_t(e)|(uint32_t(v)<<bits)|(uint32_t(orig.bar[y]>=0)<<31);
                to[j]=e;code[j]=v;tag[j]=orig.bar[y];perm[y]=j; // shadow only
                ++seen[a];++cursor;
            }
            if(ready_count==n)++full;else if(!ready_count)++none;else ++mixed;
        }
        // Check the result before reusing the replay.
        for(int y=0;y<m;y++) {
            int j=perm[y],z=orig.f[y],i=perm[z];
            if(kill[i] && !kill[j])assert(orig.bar[z]<0 && to[j]==perm[orig.f[z]]);
            else assert(to[j]==i);
            assert(tag[j]==orig.bar[y]);
            assert(int((slot[j]&0x7fffffffU)>>bits)==code[j] && int(slot[j]&mask)==to[j]);
            assert(bool(slot[j]>>31)==(tag[j]>=0));
        }
        for(int a=0;a<A;a++)g.anchor[a]=perm[orig.anchor[a]];
        g.mark=g.anchor[0];g.bar=tag;g.f=to;g.dict.code=code;
    }
    Layout q(g,0,0);
    Bank h,d;Scale t(g,q,4,h,d);
    t.c=wire;
    t.walk();t.assemble(c,expected);
    assert(t.steps+dropped==m);
    int storage=t.wm+t.am+t.map_m;
    cout<<block<<','<<c.crc<<','<<m<<','<<mode<<','<<down<<','<<full<<','<<none<<','<<mixed<<','<<lookups<<','<<dropped<<','<<t.steps<<','<<stores<<','<<fetch<<','<<t.c.edge<<','<<t.c.word<<','<<storage<<','<<stores+fetch+storage+t.c.edge+t.c.word<<'\n';
}
int main(int argc,char** argv) {
    int block=0;
    cout<<"block,crc,m,mode,down,full,none,mixed,lookups,dropped,steps,stores,fetch,edge,word,storage,total\n";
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
            int expected=checked_bytes(c);Graph g(c);++block;
            for(int mode=0;mode<3;mode++)test(block,c,g,expected,mode);
        }
    }
    return !block;
}
