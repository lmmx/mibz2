// Recompile the existing logical cache replay. Reassign spelling IDs only.
#define SCALE_LIBRARY
#include "lane_scale.cpp"

int shear(int h,int mode) {
    switch(mode) {
        case 0:return h;
        case 1:return h^((h&256)<<2);
        case 2:return h^((h&512)<<1);
        case 3:return h^((h&1024)>>1);
        case 4:return h^((h&256)>>1);
        case 5:return h^((h&128)>>2);
        case 6:return h^((h&1)<<8);
        case 7:return h^1024; // affine control
        case 8:return h^((h&3)<<8);
        default:abort();
    }
}
int main(int argc,char** argv){
    int bi=0;
    std::cout<<"block,arm,m,slots,bands,moved,edge,word,storage,total\n";
    for(int i=1;i<argc;++i){
        std::ifstream src(argv[i],std::ios::binary);assert(src);
        vector<Byte> data((std::istreambuf_iterator<char>(src)),{});
        Reader in{data,0};
        std::uint64_t win=0;
        while(in.bit+48<data.size()*8){
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL) continue;
            Column c;
            try { c=unpack(in); } catch(Incomplete&) { break; }
            win=0;
            if(c.n<65536) continue;
            int expected=int(checked_bytes(c));
            Graph g(c); ++bi;
            auto code=g.dict.code;
            auto vocab=g.dict.entries;
            int n=int(vocab.size());
            // Count from the wiring output. In a fused variant each
            // band would contribute its known span to the same histogram.
            vector<int> freq(n);
            for(int u:code)++freq[u];
            for(int mode=0;mode<13;++mode){
                vector<int> map(n);
                int moved=0;
                vector<int> order(n);std::iota(order.begin(),order.end(),0);
                int lower=mode%2?0:256;
                std::stable_sort(order.begin()+lower,order.end(),[&](int x,int y){return freq[x]>freq[y];});
                if(mode>=11)std::reverse(order.begin()+lower,order.end());
                vector<int> perm(n);for(int j=0;j<n;++j)perm[order[j]]=j;
                for(int h=0;h<n;++h){
                    int to=mode<9?shear(h,mode):perm[h];
                    if(to>=n)to=h; // keep only complete two point orbits
                    map[h]=to;
                    moved+=to!=h;
                    g.dict.entries[to]=vocab[h];
                }
                for(int h=0;h<n;++h)assert(map[mode<9?map[h]:order[h]]==h);
                for(int x=0;x<g.m;++x)g.dict.code[x]=map[code[x]];
                Bank hist, shadow;
                Scale t(g,4,hist,shadow); t.walk();t.assemble(c,expected);
                int storage=t.wm+t.am+t.map_m;
                std::cout<<bi<<','<<mode<<','<<g.m<<','<<n<<','<<g.dict.bands<<','<<moved<<','<<t.c.edge<<','<<t.c.word<<','<<storage<<','<<t.c.edge+t.c.word+storage<<'\n';
            }
        }
    }
}
