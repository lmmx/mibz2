// Transparent cross-check for this audit's well-formed, non-randomised fixtures.
// Independent bit-by-bit Huffman decoding and stable sorting of a materialised L.
// No Rust library, film fixtures, lookup tables or cost-map values are linked here.
// Run with assertions on. This is a measuring instrument, not an input validator.
#ifdef NDEBUG
#error This instrument requires assertions.
#endif
#include <algorithm>
#include <array>
#include <bit>
#include <cassert>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <iterator>
#include <numeric>
#include <string>
#include <tuple>
#include <vector>
using namespace std;
using Byte = unsigned char;
using Bytes = vector<Byte>;

struct Bits {
    Bytes data;
    size_t pos = 0;
    uint64_t get(unsigned n) {
        assert(n <= 64 && pos + n <= data.size() * 8);
        uint64_t v = 0;
        for (unsigned i = 0; i < n; ++i) {
            v = 2 * v + ((data[pos / 8] >> (7 - pos % 8)) & 1);
            ++pos;
        }
        return v;
    }
};

uint32_t crc(const Bytes& data) {
    uint32_t state = 0xffffffff;
    for (Byte c : data) {
        state ^= uint32_t(c) << 24;
        for (int i = 0; i < 8; ++i)
            state = (state << 1) ^ ((state >> 31) ? 0x04c11db7U : 0);
    }
    return ~state;
}

struct Book {
    array<vector<int>,21> symbols;
    explicit Book(Bits& b, int alphabet) {
        int width = b.get(5);
        int budget = 1 << 20;
        for (int i = 0; i < alphabet; ++i) {
            while (b.get(1)) width += b.get(1) ? -1 : 1;
            assert(width >= 1 && width <= 20);
            symbols[width].push_back(i);
            budget -= 1 << (20-width);
        }
        // A partial code can have unused prefixes.
        assert(budget >= 0);
    }
    pair<int,int> read(Bits& b) const {
        int residual = 0;
        for (int w = 1; w <= 20; ++w) {
            residual = 2*residual + int(b.get(1));
            if (residual < int(symbols[w].size())) return {symbols[w][residual], w};
            residual -= int(symbols[w].size());
        }
        throw runtime_error("unassigned prefix in fixture");
    }
};

struct Front {
    Bytes L;
    int alpha, groups, nsel;
    size_t body_bit;
    int selected=0,changes=0,zeroes=0,digits=0,two56=0,syms=0,wide=0,est=0;
    int longest=0, run_path=0;
    Bytes is_digit;
    explicit Front(Bits& b, int cap) {
        unsigned groups_used = b.get(16);
        Bytes alphabet;
        for (int g = 0; g < 16; ++g) if ((groups_used >> (15-g)) & 1)
            for (int j = 0; j < 16; ++j) if (b.get(1)) alphabet.push_back(Byte(16*g+j));
        alpha = alphabet.size()+2;
        groups = b.get(3);
        nsel = b.get(15);
        assert(groups>=2 && groups<=6 && alpha>=3 && nsel>0);
        vector<int> order(groups),sel;
        iota(order.begin(),order.end(),0);
        for (int i=0; i<nsel; ++i) {
            int rank=0;
            while (b.get(1)) ++rank;
            assert(rank<groups);
            rotate(order.begin(),order.begin()+rank,order.begin()+rank+1);
            sel.push_back(order[0]);
        }
        vector<Book> books;
        for (int g=0; g<groups; ++g) books.emplace_back(b,alpha);
        body_bit=b.pos;
        int zeros=0,place=1,previous=-1,available=0,packed=0;
        const int take=nsel>=1024 ? 3 : nsel>=64 ? 2 : 1;
        for (int i=0;;++i) {
            const int table=sel.at(i/50);
            if (i%50==0) {
                selected++;
                if (table!=previous) {++changes;available=0;}
                previous=table;
            }
            const auto [s,w]=books[table].read(b);
            if (s>=2) {
                L.insert(L.end(),zeros,alphabet[0]);
                zeroes+=zeros;
                zeros=0;place=1;
                if (s==alpha-1) break;
                rotate(alphabet.begin(),alphabet.begin()+s-1,alphabet.begin()+s);
                L.push_back(alphabet.front());
            } else {
                zeros+=(s+1)*place;
                place*=2;
                digits++;
            }
            assert(int(L.size())+zeros<=cap);
            is_digit.push_back(s<2);
            syms++;wide+=w>10;two56+=s==256;
            longest=max(longest,w);
            // Greedy packing model only. Ignores speculative reads and batch tails.
            if (s==256 || w>10) {est++;available=0;continue;}
            if (available<w || packed==take) {est++;available=10;packed=0;}
            available-=w;packed++;
        }
        // Independently classify this record stream. Count the implicit end marker in len.
        int len=syms+1,sample=digits;
        if(len>4096) {
            sample=0;
            for(int j=0;j<64;j++)
                for(int k=0;k<64;k++) sample+=is_digit.at(j*(len/64)+k);
        }
        run_path=4*len<=3*cap && sample*(len*2<=cap ? 32 : 8)>=min(len,4096);
    }
};

struct Walk {
    int n,runs=0,records=0,m=0,strips=0,hops=0,frames=0,sum_k=0,zero_k=0;
    int thick_p=0,period=0,largest=0,one_k=0;
    Bytes raw;
    Walk(const Bytes& L, int p): n(L.size()) {
        assert(p>=0 && p<n);
        vector<int> psi(n);
        iota(psi.begin(),psi.end(),0);
        stable_sort(psi.begin(),psi.end(),[&](int a,int b){return L[a]<L[b];});
        Bytes keep(n,0);
        for (int lo=0; lo<n;) {
            int hi=lo+1;
            while(hi<n && L[hi]==L[lo]) hi++;
            int width=hi-lo;
            ++runs;records+=(width+126)/127;
            if (width<=16) {
                fill(keep.begin()+lo,keep.begin()+hi,1);
            } else if (lo<=p && p<hi) {
                keep[p]=1;thick_p=1;
                strips+=(lo<p)+(p+1<hi);
            } else strips++;
            lo=hi;
        }
        m=accumulate(keep.begin(),keep.end(),0);
        assert(keep[p]);
        Bytes spelling;
        spelling.reserve(n);
        int r=p,steps=0;
        for(int t=1;t<=n;++t) {
            r=psi[r];
            spelling.push_back(L[r]);
            steps++;
            if (keep[r]) {hops++;largest=max(largest,steps);steps=0;}
            if (r==p && period==0) period=t;
        }
        assert(r==p && steps==0);
        for(int i=0;i<n;) {
            Byte c=spelling[i];
            int q=0;
            while (i<n && spelling[i]==c && q<4) {++q;++i;}
            if (q==4) {
                int k=spelling.at(i++);
                frames++;sum_k+=k;zero_k+=k==0;one_k+=k==1;q+=k;
            }
            raw.insert(raw.end(),q,c);
        }
        assert(int(raw.size())==n+sum_k-frames);
    }
};

int main(int argc,char**argv) {
    if (argc!=3 && argc!=4) return 2;
    ofstream columns;
    if(argc==4) {
        columns.open(argv[3],ios::binary);
        assert(columns);
    }
    ifstream src(argv[1],ios::binary);
    ofstream tab(argv[2]);
    assert(src && tab);
    Bits b{Bytes(istreambuf_iterator<char>(src),{})};
    int block=0,streams=0;
    tab<<"block\tstream\tstart_bit\thuffman_bit\tend_bit\tp\talpha\tgroups\tselectors\tused_groups\truns_of_selectors\thuff_syms\twide\tlongest\tpacked_model\tsymbol_256\tzero_digits\tzero_ranks\tn\tmaximal_runs\tmtf_runs\tthick_p\tm\tstrips\tperiod\thops\tlongest_hop\trle1_runs\tsum_k\tzero_k\tout_bytes\tcrc\tone_k\tlevel\trun_path\topen_path\n";
    while (b.pos<b.data.size()*8) {
        assert(b.get(24)==0x425a68);
        int level=int(b.get(8))-48;
        assert(1<=level && level<=9);
        uint32_t combined=0;
        for (;;) {
            size_t start=b.pos;
            auto magic=b.get(48);
            auto stored=b.get(32);
            if (magic==0x177245385090ULL) {assert(stored==combined);break;}
            assert(magic==0x314159265359ULL && b.get(1)==0);
            int p=b.get(24);
            Front h(b,level*100000);
            Walk w(h.L,p);
            assert(crc(w.raw)==stored);
            int rec=w.records;
            bool open=h.run_path && rec*64>=w.n && rec*100<21*w.n &&
                (rec*10<w.n || (100*w.m<=27*w.n && w.strips<=16384));
            if(argc==4 && open) {
                columns<<block<<' '<<p<<' '<<w.n<<'\n';
                columns.write(reinterpret_cast<const char*>(h.L.data()),w.n);
            }
            combined=rotl(combined,1)^uint32_t(stored);
            tab<<block<<'\t'<<streams<<'\t'<<start<<'\t'<<h.body_bit<<'\t'<<b.pos<<'\t'<<p<<'\t'
               <<h.alpha<<'\t'<<h.groups<<'\t'<<h.nsel<<'\t'<<h.selected<<'\t'<<h.changes<<'\t'
               <<h.syms<<'\t'<<h.wide<<'\t'<<h.longest<<'\t'<<h.est<<'\t'<<h.two56<<'\t'
               <<h.digits<<'\t'<<h.zeroes<<'\t'<<w.n<<'\t'<<w.runs<<'\t'<<w.records<<'\t'
               <<w.thick_p<<'\t'<<w.m<<'\t'<<w.strips<<'\t'<<w.period<<'\t'<<w.hops<<'\t'<<w.largest
               <<'\t'<<w.frames<<'\t'<<w.sum_k<<'\t'<<w.zero_k<<'\t'<<w.raw.size()<<'\t'<<stored<<'\t'<<w.one_k<<'\t'<<level<<'\t'<<h.run_path<<'\t'<<open<<endl;
            cout.write(reinterpret_cast<const char*>(w.raw.data()),w.raw.size());
            ++block;
        }
        b.pos=(b.pos+7)/8*8;
        ++streams;
    }
    cerr<<block<<" blocks, "<<streams<<" streams. All block CRCs and stream folds agree.\n";
}
