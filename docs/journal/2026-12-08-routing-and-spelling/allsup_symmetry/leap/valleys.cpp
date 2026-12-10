// Compile against the patched ordinal replay. See reproduce.sh.
#include <memory>
#define SCALE_LIBRARY
#include "valley_scale.cpp"
using namespace std;

void replay(int block,const Column& c,const Graph& g,int expected,int left,int right,bool implicit=false) {
    const int m=g.m;
    assert(m<(1<<18) && g.dict.entries.size()<=2048);
    const int carry=implicit||max(left,right)==1 ? 4 : 8;
    const int stride=left+right+1<=4 ? 8 : 16;
    Packets p(m,stride);
    FourWay wire;
    constexpr int aux=524288, labels=589824;
    int bands=0,input=0,clear=0,meet=0,seal=0,alive=0,peak=0,starts=0,spills=0;
    vector<int> l;
    array<int,257> next{};
    for(auto r:c.runs) {
        int n=r.len<=16?r.len:(c.primary>=r.source && c.primary<r.source+r.len);
        l.insert(l.end(),n,r.symbol);next[r.symbol+1]+=n;
    }
    assert(int(l.size())==m);
    for(int i=0;i<256;i++)next[i+1]+=next[i];
    constexpr int top=655360, index=720896;
    const int nb=g.dict.spans.size();
    auto produce=[&] {
        for(int i=0;i<nb;i++)bands+=wire.miss(top+i/8);
    };
    if(!left) {
        // Idealized flat, bucket-contiguous u16 queues. Ignore chunk/epoch metadata.
        for(int a:l) input+=wire.miss(aux+next[a]++/32);
        produce();
        int k=0,id=0;
        for(auto [x,n,h]:g.dict.spans)for(int j=0;j<n;j++) {
            if(!j)bands+=wire.miss(top+id++/8);
            input+=wire.miss(aux+k++/32);
            seal+=wire.miss((x+j)/16);
        }
        assert(k==m);
    } else {
        for(int x=0;x<m;x+=64)input+=wire.miss(labels+x/64);
        produce();
        for(int j=0;j<nb;j++) {
            bands+=wire.miss(top+g.dict.by_bottom[j]/8); // backfill x in bottom order
            bands+=wire.miss(index+j/16);
        }
        if(!implicit)for(int z=0;z<m*carry;z+=64)clear+=wire.miss(aux+z/64);
        unique_ptr<uint32_t[]> narrow(new uint32_t[carry==4?m:0]);
        if(carry==4 && !implicit) fill_n(narrow.get(),m,~0u);
        vector<uint64_t> wide(carry==8?m:0,~0ull);
        vector<int> seen(m); // independent audit
        auto take=[&](int z,Arm& a,bool present) {
            if(implicit && !present) {assert(!seen[z]++);return false;}
            meet+=wire.miss(aux+z*carry/64);
            auto bits=carry==4?narrow[z]:wide[z];
            bool valid=bits!=(carry==4?uint64_t(~0u):~0ull);
            assert(valid==(seen[z]++==1));
            if(valid) {a=Arm::parse(bits,2);--alive;}
            return valid;
        };
        auto send=[&](int z,Arm a) {
            assert(seen[z]==1);
            meet+=wire.miss(aux+z*carry/64);
            if(carry==4) {assert(a.n<=1);narrow[z]=a.bits(2);}
            else {assert(a.n<=3);wide[z]=a.bits(2);}
            ++alive;
        };
        auto finish=[&](Arm u,int end) {
            seal+=wire.miss(u.id*stride/64);
            int x=u.id;u.id=end;p.seal(x,u);
        };
        vector<int> pos;
        int count=0;
        array<int,256> incoming{};
        for(auto [lo,n,h]:g.dict.spans) {
            int b=g.dict.entries[h].bytes.back();
            if(count==next[b]) incoming[b]=pos.size();
            assert(n<=32768);
            pos.push_back(count);count+=n;
        }
        int cursor=0,jj=0;
        for(int b:g.dict.by_bottom) {
            bands+=wire.miss(index+jj++/16);
            bands+=wire.miss(top+b/8);
            auto [lo,n,h]=g.dict.spans[b];
            assert(lo==cursor);
            for(int x=lo;x<lo+n;x++) {
                ++cursor;
                input+=wire.miss(labels+x/64);
                int d=next[l[x]],k=pos[b]+x-lo;
                assert(d!=k);
                Arm u,v;
                bool up,down;
                if(implicit) {
                    // At d, the outstanding arm's final code is in the top band.
                    int& q=incoming[l[x]];
                    bands+=wire.miss(top+q/8);
                    auto [base,width,last]=g.dict.spans[q];
                    int rel=d-pos[q]; assert(rel>=0 && rel<width);
                    up=take(d,u,base+rel<x);
                    if(up)u.push(last);
                    if(rel+1==width)++q;
                    down=take(k,v,k<next[g.dict.entries[h].bytes.back()]);
                } else {
                    up=take(d,u,false);down=take(k,v,false);
                }
                ++next[l[x]];
                auto forward=[&](Arm a) {
                    if(implicit) {assert(a.n && a.h[a.n-1]==h);--a.n;}
                    send(k,a);
                };
                int mark=g.bar[x];
                if(mark>=0 || (!up && !down)) {
                    if(mark<0) {mark=p.used++;++starts;}
                    if(up) finish(u,mark);
                    else send(d,Arm{mark});
                    u=Arm{mark};u.push(h);
                    if(down) {
                        for(int j=0;j<v.n;j++)u.push(v.h[j]);
                        finish(u,v.id);
                    } else forward(u);
                } else if(up && down) {
                    u.push(h);
                    for(int j=0;j<v.n;j++)u.push(v.h[j]);
                    finish(u,v.id);
                } else if(up) {
                    if(u.n==left) {
                        int cut=p.used++;++spills;
                        finish(u,cut);u=Arm{cut};
                    }
                    u.push(h);forward(u);
                } else {
                    v.prepend(h);
                    if(v.n>right) {
                        int cut=p.used++;++spills;
                        int end=v.id;v.id=cut;finish(v,end);v=Arm{cut};
                    }
                    send(d,v);
                }
                peak=max(peak,alive);
            }
        }
        assert(cursor==m && !alive && p.used==A+starts+spills);
        for(int j:seen)assert(j==2);
    }
    // Rehydrate the reader's scalar shadow ONLY from completed records.
    // The checking copy of g never supplies a successor to the construction.
    Graph t=g;
    if(left) {
        t.m=p.used;t.mark=0;t.bar.assign(t.m,-1);
        t.f.resize(t.m);t.dict.code.resize(t.m);
        for(int j=0;j<A;j++) t.bar[j]=t.anchor[j]=j;
        for(int u=0;u<t.m;u++) {
            auto a=p.read(u);t.f[u]=a.id;t.dict.code[u]=a.h[0];
        }
        int q=0,x=g.mark,parts=0;
        vector<int> checked(t.m);
        for(int j=0;j<t.m;j++) {
            assert(!checked.at(q)++);
            auto a=p.read(q);
            for(int z=0;z<a.n;z++) {
                assert(g.bar[x]==(z?-1:t.bar[q]) && g.dict.code[x]==a.h[z]);
                x=g.f[x];++parts;
            }
            q=a.id;
        }
        assert(!q && x==g.mark && parts==m);
    }
    Layout model(t,0,0);Bank hist,solo;Scale run(t,model,4,hist,solo);
    if(left)run.packets=&p;
    run.c=wire;run.walk();run.assemble(c,expected);
    assert(run.steps==t.m);
    int storage=run.wm+run.am+run.map_m;
    int reader=run.c.edge+run.c.word+storage;
    cout<<block<<','<<c.crc<<','<<m<<','<<left<<right<<(implicit?"i":"")<<','<<starts<<','<<spills<<','<<t.m<<','
        <<peak<<','<<(left?stride:4)*t.m<<','<<(left?carry:2)*m<<','<<input<<','<<clear<<','
        <<bands<<','<<meet<<','<<seal<<','<<run.c.edge<<','<<run.c.word<<','<<storage<<','<<reader<<','
        <<reader+input+clear+bands+meet+seal<<'\n';
}

int main(int argc,char** argv) {
    cout<<"block,crc,m,arm,minima,spills,packets,peak_live,table_bytes,queue_bytes,input,clear,bands,meet,store,edge,word,slabs,reader,total\n";
    int block=0;
    for(int i=1;i<argc;i++) {
        ifstream src(argv[i],ios::binary);assert(src);
        vector<Byte> data((istreambuf_iterator<char>(src)),{});
        Reader in{data,0};uint64_t win=0;
        while(in.bit+48<data.size()*8) {
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL)continue;
            Column c;
            try {c=unpack(in);}catch(Incomplete&){break;}
            win=0;if(c.n<65536)continue;
            auto expected=checked_bytes(c);Graph g(c);++block;
            for(int arm:{0,11,12,21,33})replay(block,c,g,expected,arm/10,arm%10);
            replay(block,c,g,expected,2,1,true);
        }
    }
    return !block;
}
