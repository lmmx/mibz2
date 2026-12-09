// Compute the marked suspension profile of each full bzip2 corpus block.
#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <exception>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using Byte = unsigned char;
struct Incomplete {};
struct Reader {
    const std::vector<Byte>& data;
    std::size_t bit;
    unsigned read(int k) {
        if (bit+k > 8*data.size()) throw Incomplete{};
        unsigned result=0;
        while (k) {
            const int avail=8-int(bit%8), take=std::min(k,avail);
            result=(result<<take) | ((data[bit/8]>>(avail-take)) & ((1U<<take)-1));
            k-=take;
            bit+=take;
        }
        return result;
    }
};

struct Huffman {
    std::array<int,21> first{}, count{}, base{};
    std::vector<int> syms;
    void init(const std::vector<int>& lengths) {
        for (int x:lengths) ++count.at(x);
        for (int h=1; h<=20; ++h) {
            first[h]=2*(first[h-1]+count[h-1]);
            base[h]=syms.size();
            for (int i=0; i<int(lengths.size()); ++i)
                if (lengths[i]==h) syms.push_back(i);
        }
    }
    int read(Reader& in) const {
        int code=0;
        for(int h=1; h<=20; ++h) {
            code=2*code+in.read(1);
            const int idx=code-first[h];
            if(idx>=0 && idx<count[h]) return syms[base[h]+idx];
        }
        throw std::runtime_error("invalid Huffman code");
    }
};

struct Run { int source, dest, len, symbol; };
struct Column {
    std::vector<Run> runs;
    int n=0, primary=0;
    std::uint32_t crc=0;
};

Column unpack(Reader& in) {
    Column col;
    col.crc=in.read(32);
    if(in.read(1)) throw std::runtime_error("randomized block");
    col.primary=in.read(24);
    unsigned used=in.read(16);
    std::vector<int> mtf;
    for(int g=0;g<16;++g) if((used>>(15-g))&1U) {
        unsigned mask=in.read(16);
        for(int j=0;j<16;++j) if((mask>>(15-j))&1U) mtf.push_back(16*g+j);
    }
    int alpha=mtf.size()+2, groups=in.read(3), selectors=in.read(15);
    if(groups<2 || groups>6 || !selectors) throw std::runtime_error("invalid selectors");
    std::vector<int> order(groups), which;
    for(int i=0;i<groups;++i)order[i]=i;
    for(int i=0;i<selectors;++i) {
        int pos=0;
        while(in.read(1)) ++pos;
        if(pos>=groups)throw std::runtime_error("invalid selector index");
        int g=order[pos];which.push_back(g);
        std::rotate(order.begin(),order.begin()+pos,order.begin()+pos+1);
    }
    std::vector<Huffman> huff(groups);
    for(int g=0;g<groups;++g) {
        int h=in.read(5);std::vector<int> lengths;
        for(int s=0;s<alpha;++s) {
            while(in.read(1)) h+=in.read(1)?-1:1;
            if(h<1||h>20)throw std::runtime_error("invalid code length");
            lengths.push_back(h);
        }
        huff[g].init(lengths);
    }
    std::array<int,256> counts{};
    auto append=[&](int c,int len) {
        if(len<=0)return;
        if(col.n+len>900000)throw std::runtime_error("oversized block");
        if(col.runs.empty()||col.runs.back().symbol!=c)
            col.runs.push_back({col.n,0,len,c});
        else col.runs.back().len+=len;
        counts[c]+=len;
        col.n+=len;
    };
    int zeros=0,mult=1;
    for(int index=0;;++index) {
        if(index/50>=selectors)throw std::runtime_error("missing selector");
        int s=huff[which[index/50]].read(in);
        if(s<2) {
            if(mult>900000)throw std::runtime_error("invalid zero run");
            zeros+=(s+1)*mult;mult*=2;continue;
        }
        append(mtf[0],zeros);
        zeros=0;mult=1;
        if(s==alpha-1)break;
        int j=s-1,c=mtf[j];
        std::rotate(mtf.begin(),mtf.begin()+j,mtf.begin()+j+1);
        append(c,1);
    }
    int sum=0;
    for(int& count:counts){int old=count;count=sum;sum+=old;}
    for(auto& run:col.runs){run.dest=counts[run.symbol];counts[run.symbol]+=run.len;}
    return col;
}

#include <numeric>

void report_surface(const Column& column, const char* name, int number) {
    if (column.n < 65536) return;
    const int r = column.runs.size();
    constexpr int seam = 256;
    std::array<int, 256> tail;
    std::array<int, 257> interior{}, next;
    tail.fill(-1);
    next.fill(-1);
    int start_at_zero = -1;
    int last = -1;
    for (int j = 0; j < r; ++j) {
        int c = column.runs[j].symbol;
        int path = tail[c] < 0 ? c : tail[c];
        if (j == 0) start_at_zero = path;
        else {
            ++interior[path];
            tail[last] = path;
        }
        last = c;
    }
    tail[last] = seam;
    int pred = start_at_zero, q = 0;
    for (int c = 0; c < 256; ++c) if (tail[c] >= 0) {
        next[pred] = c;
        pred = tail[c];
        ++q;
    }
    next[pred] = seam;
    std::vector<int> degrees;
    std::array<bool, 257> seen{};
    for (int c = 0; c <= seam; ++c) if (next[c] >= 0 && !seen[c]) {
        int angle = 0, v = c;
        do {
            seen[v] = true;
            angle += interior[v];
            v = next[v];
        } while (v != c);
        assert(angle >= 1);
        degrees.push_back(angle - 1);
    }
    std::sort(degrees.begin(), degrees.end());
    const int k = degrees.size();
    assert(k <= q - 1 && (r + 1 - k) % 2 == 0);
    // Independent calculation directly using the two orders of run IDs.
    std::vector<int> bottom(r + 2), sigma(r + 1);
    std::iota(bottom.begin(), bottom.end(), 0);
    std::stable_sort(bottom.begin()+1,bottom.end()-1,[&](int a,int b){
        return column.runs[a-1].symbol < column.runs[b-1].symbol;
    });
    for (int i=0;i<=r;++i) sigma[bottom[i]]=bottom[i+1]-1;
    std::vector<int> direct;
    for (int i=0;i<=r;++i) if (sigma[i]>=0) {
        int v=i, angle=0;
        do { int w=sigma[v];sigma[v]=-1;angle+=(v>0 && v<r);v=w; } while(v!=i);
        direct.push_back(angle-1);
    }
    std::sort(direct.begin(),direct.end());
    assert(direct==degrees);
    std::cout << name << ',' << number << ',' << column.n << ',' << r << ',' << q << ',' << k << ',' << (r + 1 - k) / 2 << ',';
    for (unsigned i = 0; i < degrees.size(); ++i) {
        if (i) std::cout << ' ';
        std::cout << degrees[i];
    }
    std::cout << '\n';
}

int main(int argc,char** argv) {
    constexpr std::uint64_t magic=0x314159265359ULL, mask=(1ULL<<48)-1;
    std::cout<<"window,block,n,r,q,kappa,genus,zero_orders_including_marked_regular_points\n";
    for(int file=1;file<argc;++file) {
        std::ifstream stream(argv[file],std::ios::binary);
        if(!stream) return 2;
        std::vector<Byte> bytes((std::istreambuf_iterator<char>(stream)),{});
        Reader in{bytes,0};
        int nwhole=0; std::uint64_t window=0;
        try {
            while(in.bit<bytes.size()*8) {
                window=((window<<1)|in.read(1))&mask;
                if(window==magic) {
                    auto col=unpack(in);
                    report_surface(col, argv[file], nwhole++);
                    window=0;
                }
            }
        } catch (Incomplete&) {}
    }
}
