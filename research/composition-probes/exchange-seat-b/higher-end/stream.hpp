// Trusted admitted columns. The residual region keeps both endpoint copies.
struct StreamPlane {
    std::unique_ptr<uint64_t[]> body;
    vector<uint64_t> heads;
    explicit StreamPlane(int end):body(new uint64_t[end+1]),heads((end+64)/64+1) {}
    void put(int e,int peer,int width,int word) {
        body[e]=uint64_t(peer)|(uint64_t(width)<<21)|(uint64_t(word)<<41);
        heads[1+e/64]|=uint64_t(1)<<(e%64);
    }
    End get(int e) const { return End::read(body[e]); }
    uint64_t window(int e) const {
        const int j=1+e/64, bit=e%64;
        uint64_t w=heads[j]<<(63-bit);
        if(bit<63) w|=heads[j-1]>>(bit+1);
        return w;
    }
};

static inline __attribute__((always_inline)) void write_pair(
    StreamPlane* sides,int m,int x,int y,int width,int word) {
    if(x>=y || y<=m) sides[0].put(x,y,width,word);
    if(y>=x || x<=m) sides[1].put(y,x,width,word);
}

__attribute__((noinline)) static void stream_cuts(StreamPlane* sides,int R,int m,vector<Rule>& rules) {
    asm volatile("# count_stream_cuts");
    while(R>m) {
        uint64_t front=sides[0].window(R), back=sides[1].window(R), mask=front|back;
        int far=0, stop=R, at[2]={R,R};
        End active[2]{};
        for(int i=0;i<8 && mask;++i) {
            int bit=__builtin_clzll(mask), e=R-bit;
            if(e<=m || e<=far) break;
            uint64_t flag=(uint64_t(1)<<63)>>bit;
            // Hold rejected operands separately so the carry still refers to
            // the last accepted pair.
            End p[2]={active[0],active[1]};
            int a=at[0], b=at[1];
            if(front&flag) { a=e; p[0]=sides[0].get(e); }
            if(back&flag) { b=e; p[1]=sides[1].get(e); }
            int lo=std::max(a-p[0].width,b-p[1].width);
            far=std::max({far,p[0].peer,p[1].peer});
            if(far>lo) break;
            int code=p[0].word+p[1].word;
            if(p[0].word && p[1].word) {
                code=rules.size();
                rules.push_back({p[0].word,p[1].word,rules[p[0].word].len+rules[p[1].word].len});
            }
            write_pair(sides,m,p[1].peer-(b-e),p[0].peer-(a-e),e-lo,code);
            active[0]=p[0]; active[1]=p[1]; at[0]=a; at[1]=b;
            stop=lo;
            mask^=flag;
        }
        if(stop>=R) std::abort();
        for(int s: {0,1}) {
            int trim=at[s]-stop;
            End p=active[s];
            if(trim<p.width) {
                int e=p.peer-trim;
                write_pair(sides,m,s==0?stop:e,s==1?stop:e,p.width-trim,p.word);
            }
        }
        R=stop;
    }
}

__attribute__((noinline)) static void seed_planes(const vector<Node>& initial,const int* tails,
    int R,int m,vector<std::array<int,2>>& ends,StreamPlane* sides) {
    asm volatile("# count_stream_seed");
    for(int s:{0,1}) {
        int pos=R;
        for(int i=tails[s];i>=0;i=initial[i].prev[s]) {
            ends[i][s]=pos;
            pos-=initial[i].w;
        }
    }
    for(size_t i=0;i<initial.size();++i)
        write_pair(sides,m,ends[i][0],ends[i][1],initial[i].w,initial[i].id);
}

extern "C" { unsigned long long cut_ir=0, seed_ir=0, scalar_ir=0; }
static unsigned long long verify_stream(const vector<Node>& initial,const int* tails,
    int R,int m,const vector<Node>& final,const int* ft,const vector<Rule>& expected) {
    StreamPlane sides[2]={StreamPlane(R),StreamPlane(R)};
    vector<std::array<int,2>> ends(initial.size());
    seed_planes(initial,tails,R,m,ends,sides);
    vector<Rule> rules(257,{0,0,1});
    rules.reserve(expected.size());
    cut_ir=0;
    stream_cuts(sides,R,m,rules);
    unsigned long long cost=cut_ir;
    assert(rules.size()==expected.size());
    for(size_t i=257;i<rules.size();++i)
        assert(rules[i].x==expected[i].x && rules[i].y==expected[i].y && rules[i].len==expected[i].len);
    for(int s:{0,1}) {
        int pos=m;
        for(int i=ft[s];i>=0;i=final[i].prev[s]) {
            ends[i][s]=pos;
            End got=sides[s].get(pos);
            assert(got.width==final[i].w && got.word==final[i].id);
            pos-=got.width;
        }
        assert(pos==0);
    }
    for(int i=ft[0];i>=0;i=final[i].prev[0])
        for(int s:{0,1}) assert(sides[s].get(ends[i][s]).peer==ends[i][1-s]);
    return cost;
}
