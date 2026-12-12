// Two addresses determined by the same reservoir. Trusted, pinned codes only.
#include "book.hpp"

struct Dispatch {
    U distance=0, count=0;
};

// Treat each input integer as a big-endian bit string of the stated width.
Dispatch prefix(const Book& book,U word,U width,U at,U stop,U cap) {
    Dispatch result;
    while (at<stop) {
        U node=0, bit=at;
        while (!book.tree[node].len && bit<width) {
            const U b=(word>>(width-1-bit++))&1;
            node=book.tree[node].child[b]; assert(node);
        }
        auto &tag=book.tree[node];
        if (!tag.len || tag.kind==3 || result.distance+tag.len>cap) break;
        ++result.count;
        result.distance+=tag.len;
        at+=tag.len;
    }
    return result;
}

struct alignas(64) Roots {
    array<uint8_t,2048> high;
    array<L,256> low;
    void build(const Book& book,U w) {
        for (U i=0;i<2048;++i) {
            const auto [d,c]=prefix(book,i,11,0,w-8,31);
            assert(c<=8 && d<=27);
            high[i]=c?uint8_t((d<<3)|(c-1)):0;
        }
        for (U i=0;i<256;++i) {
            L all=0;
            for (U a=0;a<8;++a) {
                const auto [d,c]=prefix(book,i,8,a,8,15);
                assert(c<=8 && d<=15);
                all|=L((d<<4)|c)<<(a*8);
            }
            low[i]=all;
        }
    }
};
static_assert(sizeof(Roots)==4096);

// The decoder of an independent packet has only the sentinel-framed word
// and its selector. No bit or symbol address from a previous packet is used.
U expand(const Book& book,U packet,vector<U>& out) {
    assert(packet>1);
    U left=31u-__builtin_clz(packet), n=0;
    while (left) {
        U node=0;
        while (book.tree[node].symbol==none) {
            assert(left);
            node=book.tree[node].child[(packet>>--left)&1]; assert(node);
        }
        out.push_back(book.tree[node].symbol);
        ++n;
    }
    return n;
}

U reservoir(const Bits& bits,U pos) {
    L x=0;
    for (U i=0;i<5;++i) x=(x<<8)|bits.bytes.at(pos/8+i);
    return U(x>>(8-pos%8));
}

struct Transfer {
    vector<U> words,dir;
    U cold=0,first=0,short_high=0,truncate=0,skip=0,max_length=0;
    U end=0;
};

// No reference symbols, EOB position, code-boundary array or future query.
Transfer launch(const Bits& input,U pos,const vector<Book>& books,
                const vector<pair<U,U>>& runs,U w) {
    array<Roots,6> tables;
    for (U g=0;g<books.size();++g)
        if (books[g].tree.size()>1) tables[g].build(books[g],w);
    Transfer t;
    for (auto [g,n]:runs) {
        const auto &book=books.at(g);
        const auto &tab=tables.at(g);
        assert(book.tree.size()>1);
        bool end=false;
        while (n) {
            const U x=reservoir(input,pos);
            const U hi=tab.high[x>>21];
            const L lo=tab.low[(x>>(32-w))&255];
            U d=hi>>3,c=(hi&7)+1;
            if (!d || c>n) {
                // Includes EOB. Charge the failed root plus a one-code fallback.
                t.first+=!d;
                ++t.cold;
                d=0; c=1;
                U node=0;
                while (book.tree[node].symbol==none) {
                    assert(d<20);
                    node=book.tree[node].child[(x>>(31-d++))&1]; assert(node);
                }
                end=book.tree[node].kind==3;
            } else if (d<w-8) {
                ++t.short_high;
            } else if (d<w) {
                const U tail=U(lo>>((d-(w-8))*8))&255;
                if (c+(tail&15)<=n) {
                    c+=tail&15; d+=tail>>4;
                } else ++t.truncate;
            }
            assert(0<d && d<=30 && c && c<=n);
            t.max_length=max(t.max_length,d);
            t.skip+=d<w;
            t.words.push_back((1u<<d)|(x>>(32-d)));
            pos+=d; n-=c;
            if (end) break;
        }
        assert(t.words.size()<(1u<<29));
        t.dir.push_back((U(t.words.size())<<3)|g);
        if (end) { t.end=pos; return t; }
    }
    assert(false && "no end code");
    return {};
}

struct Check {
    U n=0, largest=0;
};

// Verify every boundary and all symbol values. One run-directory word gives
// selector and packet limit. Neither the packet counts nor the raw bytes
// are passed to the evaluator.
Check evaluate(const Transfer& t,const vector<Book>& books,
               const vector<pair<U,U>>& runs,const vector<U>& truth) {
    vector<U> out;
    U i=0, biggest=0;
    for (U j=0;j<t.dir.size();++j) {
        const U dir=t.dir[j], g=dir&7;
        assert(g==runs.at(j).first && i<(dir>>3));
        const U before=U(out.size());
        for (;i<(dir>>3);++i)
            biggest=max(biggest,expand(books[g],t.words[i],out));
        U cnt=U(out.size())-before;
        if (j+1==t.dir.size()) assert(cnt<=runs[j].second);
        else assert(cnt==runs[j].second);
    }
    assert(i==t.words.size() && out==truth);
    return {U(out.size()),biggest};
}

int main(int argc,char **argv) {
    assert(argc==3);
    ifstream src(argv[1],ios::binary),in(argv[2],ios::binary);
    assert(src && in);
    Bits input;
    for (int c;(c=src.get())>=0;) input.bytes.push_back((unsigned char)c);
    assert(input.bytes.size()==11854933);
    auto one=input.bytes;
    for (U i=1;i<4;++i) input.bytes.insert(input.bytes.end(),one.begin(),one.end());
    cout<<"i\tdigits\tw\tpackets\tselector_records\tcold\tfirst\tshort_high\ttruncate\tunder_w\tmax_bits\tmax_codes\tsymbols\n";
    array<vector<array<U,12>>,431> first;
    for (U i=0;i<1724;++i) {
        const U start=le(in,4),end=le(in,4),alpha=le(in,4),ng=le(in,4),nr=le(in,4),ns=le(in,4);
        assert(ng<=6 && alpha<=258 && ns<=900001 && end>start);
        for (U k=0;k<5;++k) le(in,4);
        vector<vector<U>> lens(ng,vector<U>(alpha));
        for (auto &v:lens) for (U &x:v) x=le(in,1);
        vector<pair<U,U>> runs;
        for (U j=0;j<nr;++j) {
            const U g=le(in,1),n=le(in,2);
            assert(g<ng && n && (!j || runs.back().first!=g));
            runs.emplace_back(g,n*50);
        }
        vector<U> truth(ns);
        for (U &x:truth) x=le(in,2);
        for (U digits:{1u,0u}) {
            vector<Book> books;
            for (const auto &v:lens) books.emplace_back(v,digits!=0);
            for (U w:{15u,16u}) {
                auto t=launch(input,start,books,runs,w);
                assert(t.end==end);
                auto [n,largest]=evaluate(t,books,runs,truth);
                array<U,12> row={digits,w,U(t.words.size()),U(t.dir.size()),t.cold,t.first,
                                 t.short_high,t.truncate,t.skip,t.max_length,largest,n};
                if (i<431) {
                    cout<<i;
                    for (U x:row) cout<<'\t'<<x;
                    cout<<'\n';
                    first[i].push_back(row);
                } else {
                    const auto index=2*(1-digits)+(w-15);
                    assert(first[i%431].at(index)==row);
                }
            }
        }
    }
    assert(in.peek()==EOF && cout);
}
