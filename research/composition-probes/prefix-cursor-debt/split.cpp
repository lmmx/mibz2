#include "roots.hpp"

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
