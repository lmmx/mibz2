// C++17. Use the generated lane_scale.cpp of reread/prepare.py unchanged.
#define SCALE_LIBRARY
#include "lane_scale.cpp"

// Direct compact rank over used keys 2*x or 2*f(x)+1.
// Costs in cache-line fills. Calls generating cross-checks are outside the model.
struct Form {
    Scale& t;
    const Graph& g;
    Layout& q;
    bool shift,grant;
    int old=0,dir=0,fetch=0,put=0,gathers=0;
    vector<U> words,out,base;
    vector<uint64_t> keys;
    V done;
    int edge(int x) const {return 8*65536+x/16;}
    int keyline(int x) const {return 9*65536+x/8;}
    int prefix(int x) const {return 10*65536+x/16;}
    int key(int x,int y) const {return 2*min(x,y)+(y<x);}
    Form(Scale& s, bool moved, bool free_second):
        t(s),g(t.g),q(t.layout),shift(moved),grant(free_second),
        words(g.m),out(g.m),base((2*g.m+63)/64),keys(base.size()),done(g.m){}
    bool miss(int line){return t.c.miss(line);}
    void rank_init(){
        for(int j=0;j<(int)keys.size();j+=8)dir+=miss(keyline(j));
        for(auto [lo,w,h]:g.dict.spans) for(int x=lo;x<lo+w;x++){
            int y=g.f[x]; // already delivered by the band/queue
            assert(x!=y);
            // With a second free delivery, save only descending destinations.
            if(!grant||x>y||(shift&&g.bar[x]>=0)){
                old+=miss(edge(x));
                words[x]=U(h)<<q.bits|y;
            }
            int k=key(x,y),j=k/64;
            dir+=miss(keyline(j));
            uint64_t bit=uint64_t{1}<<(k%64);
            assert(!(keys[j]&bit));
            keys[j]|=bit;
        }
        int sum=0;
        for(int j=0;j<(int)keys.size();j++){
            dir+=miss(keyline(j));
            dir+=miss(prefix(j));
            base[j]=sum;
            sum+=__builtin_popcountll(keys[j]);
        }
        assert(sum==g.m);
    }
    int rank(int k){
        int j=k/64;
        dir+=miss(keyline(j));
        dir+=miss(prefix(j));
        uint64_t bit=uint64_t{1}<<(k%64);
        assert(keys[j]&bit);
        return base[j]+__builtin_popcountll(keys[j]&(bit-1));
    }
    int locate(int x) {
        // Even key present iff f(x)>x. Otherwise gather f(x).
        int k=2*x;
        dir+=miss(keyline(k/64));
        if(!(keys[k/64]>>(k%64)&1)){
            fetch+=miss(edge(x)); ++gathers;
            int y=words[x]&((1U<<q.bits)-1);
            assert(y<x);
            k=2*y+1;
        }
        return rank(k);
    }
    void issue(int x,int y,U code){
        int a=rank(key(x,y)),b=locate(y);
        // The same successor bits go in the same slots for both windows.
        put+=miss(q.base+a/16);
        out[a]=b|(out[a]&(~0u<<q.bits));
        assert(!(done[a]&1)); done[a]|=1;
        int slot=shift ? b:a;
        put+=miss(q.base+slot/16);
        out[slot]=(out[slot]&((1u<<q.bits)-1))|(code<<q.bits);
        assert(!(done[slot]&2)); done[slot]|=2;
        assert(slot==q.address[x]);
    }
    void run(){
        rank_init();
        // The shifted control splits each entry into two masked updates.
        // Start with initialized scratch. Explicitly price the clearing pass.
        if(shift)for(int j=0;j<g.m;j+=16)put+=miss(q.base+j/16);
        if(grant){
            for(auto [lo,w,h]:g.dict.spans)for(int x=lo;x<lo+w;x++)issue(x,g.f[x],h);
        }else for(int x=0;x<g.m;x++){
            fetch+=miss(edge(x));
            U v=words[x];issue(x,v&((1u<<q.bits)-1),v>>q.bits);
        }
        for(int x:g.anchor){
            if(shift){
                fetch+=miss(edge(x));
                assert(locate(words[x]&((1u<<q.bits)-1))==q.address[x]);
            }else assert(locate(x)==q.address[x]);
        }
        assert(count(done.begin(),done.end(),3)==g.m);
        assert(out==q.direct);
        q.direct.swap(out);
    }
};
void labels(Layout& q,const V& a,bool shift){
    const Graph& g=q.g;
    V key(g.m,-1);
    for(int x=0;x<g.m;x++){
        int y=shift?g.f[x]:x,z=g.f[y];
        q.address[x]=a[y];
        int& k=key.at(a[y]); assert(k<0);
        k=2*min(y,z)+(z<y);
    }
    for(int j=1;j<g.m;j++)assert(key[j]>key[j-1]);
    for(int x=0;x<g.m;x++)
        q.direct[q.address[x]]=q.address[g.f[x]]|(U(g.dict.code[x])<<q.bits);
}
void test(int block,Column& c){
    int expected=checked_bytes(c);
    Graph g(c);
    Both data{g.m,g.f,V(g.m)};
    for(int x=0;x<g.m;x++)data.g[g.f[x]]=x;
    Map a(data,2,true);
    // cold_after (cold walk), wired (from first write), replay (free second band stream)
    for(int arm=0;arm<4;arm++){
        Layout q(g,arm==1,0);
        if(arm>=2)labels(q,a.addr,arm==3);
        for(int offset:{0,341,683}) for(int mode=0;mode<3;mode++){
            if((arm==1 && mode)||(arm<2 && mode==2))continue;
            q.base=offset; Bank h,j; Scale t(g,q,4,h,j);
            Form f(t,arm==3,mode==2);
            if(mode&&arm==0){
                for(auto [lo,w,code]:g.dict.spans)for(int x=lo;x<lo+w;x++)f.put+=t.c.miss(q.base+x/16);
            }else if(mode)f.run();
            t.walk();t.assemble(c,expected);
            for(int x:g.anchor)assert(!q.tagged[x]);
            int storage=t.wm+t.am+t.map_m;
            int total=t.c.edge+t.c.word+storage+f.old+f.dir+f.fetch+f.put;
            cout<<block<<','<<c.crc<<','<<g.m<<','<<arm<<','<<mode<<','<<offset<<','<<f.gathers
                <<','<<f.old<<','<<f.dir<<','<<f.fetch<<','<<f.put<<','<<t.c.edge<<','<<t.c.word
                <<','<<storage<<','<<total<<'\n';
        }
    }
}
int main(int argc,char** argv){
    int blocks=0;
    cout<<"block,crc,m,arm,mode,offset,gathers,old,dir,fetch,put,edge,word,storage,total\n";
    for(int i=1;i<argc;i++){
        ifstream src(argv[i],ios::binary);assert(src);
        vector<Byte> data((istreambuf_iterator<char>(src)),{});
        Reader in{data,0};uint64_t win=0;
        while(in.bit+48<data.size()*8){
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL)continue;
            Column c;
            try {c=unpack(in);}catch(Incomplete&){break;}
            win=0;if(c.n>=65536)test(++blocks,c);
        }
    }
    return !blocks;
}
