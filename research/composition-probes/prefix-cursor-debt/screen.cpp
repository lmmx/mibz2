// Local valid-input rejection screen. The alternatives get decoded headers for free.
#include "roots.hpp"
#include <chrono>
#include <cstring>

struct Block {
    U start, end;
    vector<Book> books;
    vector<pair<U,U>> runs;
    vector<U> truth;
    explicit Block(istream &in) {
        start=le(in,4); end=le(in,4);
        const U alpha=le(in,4),ng=le(in,4),nr=le(in,4),ns=le(in,4);
        assert(ng<=6 && alpha<=258 && ns<=900001 && end>start);
        for (U k=0;k<5;++k) le(in,4);
        for (U g=0;g<ng;++g) {
            vector<U> lens(alpha);
            for (U &x:lens) x=le(in,1);
            books.emplace_back(lens,false);
        }
        for (U j=0;j<nr;++j) {
            const U g=le(in,1),n=le(in,2);
            assert(g<ng && n && books[g].tree.size()>1);
            runs.emplace_back(g,n*50);
        }
        truth.resize(ns);
        for (U &x:truth) x=le(in,2);
    }
};

using Cache=array<Roots,6>;
void build(const Block& b,Cache& cache) {
    for (U g=0;g<b.books.size();++g)
        if (b.books[g].tree.size()>1) cache[g].build(b.books[g],16);
}

struct Totals {
    L symbols=0, packets=0, cold=0, digest=0;
    void verify() const {
        assert(symbols==4*24979299ULL && packets==25516624 && cold==614220);
    }
};

struct Buffers {
    vector<U> out,dir;
    Buffers():out(900001),dir(32768) {}
};

// A supplied and checked prefix view into the compressed input. Every
// block is followed by at least the 80-bit stream terminator on this pin.
template<bool emit>
__attribute__((noinline))
void step(const Bits& src,const Block& b,const Cache& cache,Buffers& buf,Totals& total,bool check) {
    assert(b.end/8+8<=src.bytes.size());
    U p=b.start,k=0,nruns=0,cold=0,syms=0;
    bool end=false;
    for (auto [g,n]:b.runs) {
        const auto &tables=cache[g];
        const auto &book=b.books[g];
        while (n) {
            L raw;
            if (p>=b.end) abort();
            memcpy(&raw,src.bytes.data()+p/8,8);
            const U x=U((__builtin_bswap64(raw)<<(p&7))>>32);
            const U hi=tables.high[x>>21];
            const L lo=tables.low[(x>>16)&255];
            U d=hi>>3, c=(hi&7)+1;
            const U tail=U(lo>>((d&7)*8))&255;
            if (!d || c>n) {
                ++cold;
                U node=0;
                d=0; c=1;
                while (book.tree[node].symbol==none) {
                    assert(d<20);
                    node=book.tree[node].child[(x>>(31-d++))&1]; assert(node);
                }
                end=book.tree[node].kind==3;
            } else if (d>=8 && d<16 && c+(tail&15)<=n) {
                d+=tail>>4; c+=tail&15;
            }
            if constexpr(emit) buf.out.at(k)=(1u<<d)|(x>>(32-d));
            ++k; p+=d; syms+=c; n-=c;
            if (end) break;
        }
        if constexpr(emit) buf.dir.at(nruns)=(k<<3)|g;
        ++nruns;
        if (end) break;
    }
    assert(end && p==b.end && syms==b.truth.size());
    total.symbols+=syms; total.packets+=k; total.cold+=cold;
    if constexpr(emit) {
        // Make the complete result visible without charging the evaluator.
        asm volatile("" : : "g"(buf.out.data()),"g"(buf.dir.data()) : "memory");
        if (check) {
            Transfer t;
            t.words.assign(buf.out.begin(),buf.out.begin()+k);
            t.dir.assign(buf.dir.begin(),buf.dir.begin()+nruns);
            evaluate(t,b.books,b.runs,b.truth);
            for (auto &v:{&t.words,&t.dir})
                for (U word:*v) total.digest=(total.digest^word)*1099511628211ULL;
        }
    }
}

template<bool supplied,bool emit>
void screen(const Bits& src,const vector<Block>& a,char id) {
    vector<Cache> ready(supplied?a.size():1);
    Buffers buf;
    if constexpr(supplied) for (U i=0;i<a.size();++i) build(a[i],ready[i]);
    auto pass=[&](bool check){
        Totals t;
        for (U i=0;i<a.size();++i) {
            if constexpr(!supplied) build(a[i],ready[0]);
            step<emit>(src,a[i],ready[supplied?i:0],buf,t,check);
        }
        return t;
    };
    auto warm=pass(true);
    warm.verify();
    auto start=chrono::steady_clock::now();
    auto t=pass(false);
    auto ns=chrono::duration_cast<chrono::nanoseconds>(chrono::steady_clock::now()-start);
    t.verify();
    cout<<id<<' '<<ns.count()<<' '<<t.symbols<<' '<<t.packets<<' '<<t.cold<<' '<<warm.digest<<'\n';
}

int main(int argc,char **argv) {
    assert(argc==4);
    ifstream src(argv[1],ios::binary),in(argv[2],ios::binary);
    assert(src && in);
    Bits bits;
    for (int c;(c=src.get())>=0;) bits.bytes.push_back((unsigned char)c);
    assert(bits.bytes.size()==11854933);
    auto copy=bits.bytes;
    for (U k=1;k<4;++k) bits.bytes.insert(bits.bytes.end(),copy.begin(),copy.end());
    vector<Block> a;
    a.reserve(1724);
    for (U i=0;i<1724;++i) a.emplace_back(in);
    assert(in.peek()==EOF);
    switch(argv[3][0]) {
        case 'A': screen<true,false>(bits,a,'A'); break;
        case 'B': screen<false,true>(bits,a,'B'); break;
        case 'P': screen<true,true>(bits,a,'P'); break;
        default: abort();
    }
}
