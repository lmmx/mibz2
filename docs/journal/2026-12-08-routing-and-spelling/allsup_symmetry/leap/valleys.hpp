// Open-ended paths through a rank prefix. Minima start routes, maxima close them.
// Test 11-bit dictionary, 18-bit endpoint, at most 7 symbols per record.
using Wide = __uint128_t;
struct Arm {
    int id=0,n=0;
    array<int,7> h{};
    void push(int x) { assert(n<7 && x>=0 && x<2048); h[n++]=x; }
    void prepend(int x) {
        assert(n<7);
        for(int j=n;j;j--) h[j]=h[j-1];
        h[0]=x; ++n;
    }
    Wide bits(int lenbits) const {
        assert(0<=id && id<(1<<18) && n<(1<<lenbits));
        Wide z=id|(n<<18);
        for(int j=0;j<n;j++) z|=Wide(h[j])<<(18+lenbits+11*j);
        return z;
    }
    static Arm parse(Wide z,int lenbits) {
        Arm a{int(z&262143),int((z>>18)&((1<<lenbits)-1))};
        for(int j=0;j<a.n;j++) a.h[j]=(z>>(18+lenbits+11*j))&2047;
        return a;
    }
};
struct Packets {
    int stride,used=A;
    vector<uint64_t> small;
    vector<Wide> big;
    vector<Byte> written; // audit
    Packets(int m,int k):stride(k),written(m) {
        if(k==8) small.resize(m);
        else big.resize(m);
    }
    Arm read(int x) const {
        assert(written.at(x));
        if(stride==16) return Arm::parse(big[x],3);
        // Two count bits, with 0 denoting four. Decode all four fields first.
        auto z=small[x]; int n=(z>>18)&3;
        Arm p{int(z&262143),n?n:4};
        for(int j=0;j<p.n;j++) p.h[j]=(z>>(20+11*j))&2047;
        return p;
    }
    void seal(int x,Arm p) {
        assert(!written.at(x) && p.n>=1); written[x]=1;
        if(stride==16) big[x]=p.bits(3);
        else {
            assert(p.n<=4);
            uint64_t z=p.id|((p.n&3)<<18);
            for(int j=0;j<p.n;j++) z|=uint64_t(p.h[j])<<(20+11*j);
            small[x]=z;
        }
        auto a=read(x);
        assert(a.id==p.id && a.n==p.n);
        for(int j=0;j<p.n;j++) assert(a.h[j]==p.h[j]);
    }
};
