// Recover the last column L of every CRC-checked block written by
// docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py,
// check it by inverting it back to the RLE1 block, apply the frozen Open admission rule of
// assembly_open_census.cpp (records*64 >= n, records*100 < 21n, n <= 900000), and dump the first
// 117 admitted blocks as train/ and the next 116 as heldout/ (numbered from 0) with .L and .primary.
// original_column() and rle1() are copied verbatim from assembly_open_census.cpp at
// lmmx/mibz2@4432f609a4f2a8144d6838e457372fdf64a6077e.
// c++ -O2 -std=c++17 prep.cpp -o prep ; ./prep OUT_DIR BLOCK_DIR/*.block
#include <algorithm>
#include <array>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>
#include <vector>

using Bytes = std::vector<unsigned char>;
using Ints = std::vector<int>;


void require(bool value, const char *message) {
    if (!value) throw std::runtime_error(message);
}

// Independent Huffman / RLE2 / MTF expansion of the CRC-verified single-block stream.
// This checks the actual last column even if two RLE1 spellings have the same CRC.
Bytes original_column(const std::filesystem::path &path, int primary, int n) {
    std::ifstream f(path,std::ios::binary);
    Bytes data((std::istreambuf_iterator<char>(f)),{});
    size_t pos=32+48+32;
    auto take=[&](int width) {
        int value=0;
        while (width--) {
            require(pos/8<data.size(),"truncated bitstream");
            value=(value<<1) | ((data[pos/8]>>(7-pos%8)) & 1);
            ++pos;
        }
        return value;
    };
    require(take(1)==0 && take(24)==primary,"block header mismatch");
    int groups_used=take(16);
    Bytes mtf;
    for (int group=0;group<16;++group) if (groups_used & (1<<(15-group))) {
        int used=take(16);
        for (int b=0;b<16;++b) if (used & (1<<(15-b))) mtf.push_back(group*16+b);
    }
    const int group_count=take(3), selector_count=take(15), eob=mtf.size()+1;
    require(group_count>=2 && group_count<=6,"group count");
    Ints group_order{0,1,2,3,4,5}, selectors(selector_count);
    for (int &selector:selectors) {
        int j=0;
        while (take(1)) ++j;
        require(j<group_count,"invalid selector");
        selector=group_order[j];
        std::rotate(group_order.begin(),group_order.begin()+j,group_order.begin()+j+1);
    }
    struct Table {
        std::array<Ints,21> symbols;
        std::array<int,21> first{};
    };
    std::vector<Table> tables(group_count);
    for (Table &t:tables) {
        int length=take(5);
        for (int symbol=0;symbol<=eob;++symbol) {
            while (take(1)) length+=take(1) ? -1 : 1;
            require(length>=1 && length<=20,"code length");
            t.symbols[length].push_back(symbol);
        }
        for (int k=1;k<=20;++k)
            t.first[k]=2*(t.first[k-1]+int(t.symbols[k-1].size()));
    }
    Bytes last;
    last.reserve(n);
    int run=0,place=1;
    for (int sel:selectors) {
        const Table &t=tables[sel];
        for (int j=0;j<50;++j) {
            int code=0,symbol=-1;
            for (int k=1;k<=20;++k) {
                code=2*code+take(1);
                int offset=code-t.first[k];
                if (offset>=0 && offset<int(t.symbols[k].size())) {
                    symbol=t.symbols[k][offset];
                    break;
                }
            }
            require(symbol>=0,"invalid prefix");
            if (symbol<=1) {
                run+=(symbol+1)*place;
                require(run<=n,"bad RLE2 length");
                place*=2;
            } else {
                last.insert(last.end(),run,mtf.front());
                require(int(last.size())<=n,"RLE2 overflow");
                run=0; place=1;
                if (symbol==eob) return last;
                std::rotate(mtf.begin(),mtf.begin()+symbol-1,mtf.begin()+symbol);
                last.push_back(mtf.front());
            }
        }
    }
    throw std::runtime_error("missing EOB");
}

Bytes rle1(const Bytes &decoded) {
    Bytes block;
    for (size_t i=0; i<decoded.size();) {
        size_t end=i+1;
        while (end < decoded.size() && decoded[end] == decoded[i] && end-i < 255) ++end;
        int length = end-i;
        block.insert(block.end(),std::min(length,4),decoded[i]);
        if (length>=4) block.push_back(length-4);
        i=end;
    }
    return block;
}

int main(int argc, char **argv) try {
    require(argc == 433, "expected OUT_DIR and 431 sorted .block files");
    const std::filesystem::path out(argv[1]);
    std::filesystem::create_directories(out / "train");
    std::filesystem::create_directories(out / "heldout");
    int admitted = 0;
    for (int i = 2; i < argc; ++i) {
        std::ifstream f(argv[i], std::ios::binary);
        unsigned char head[4]{};
        f.read(reinterpret_cast<char*>(head), 4);
        require(bool(f), "cannot read block header");
        int primary = head[0] + (head[1] << 8) + (head[2] << 16) + (head[3] << 24);
        Bytes decoded((std::istreambuf_iterator<char>(f)), {});
        Bytes w = rle1(decoded);
        const int n = int(w.size());
        std::filesystem::path coded(argv[i]);
        Bytes L = original_column(coded.replace_extension(".coded"), primary, n);
        require(int(L.size()) == n && primary < n, "column length");
        // Independent inversion check: forward walk from the primary spells w.
        std::array<int, 256> base{};
        for (auto c : L) ++base[c];
        int acc = 0;
        for (int &b : base) { int x = b; b = acc; acc += x; }
        Ints fl(n);
        for (int r = 0; r < n; ++r) fl[base[L[r]]++] = r;
        for (int k = 0, r = primary; k < n; ++k) { r = fl[r]; require(L[r] == w[k], "column does not invert to block"); }
        int records = 0;
        for (int s = 0; s < n;) {
            int e = s + 1;
            while (e < n && L[e] == L[s]) ++e;
            records += (e - s + 126) / 127;
            s = e;
        }
        if (records * 64 < n || records * 100 >= n * 21 || n > 900000) continue;
        ++admitted;
        if (admitted > 233) break;
        auto dir = out / (admitted <= 117 ? "train" : "heldout");
        int id = admitted <= 117 ? admitted - 1 : admitted - 118;
        std::ofstream(dir / (std::to_string(id) + ".L"), std::ios::binary)
            .write(reinterpret_cast<const char*>(L.data()), n);
        std::ofstream(dir / (std::to_string(id) + ".primary")) << primary << '\n';
        std::ofstream(dir / (std::to_string(id) + ".name")) << std::filesystem::path(argv[i]).filename().string() << '\n';
    }
    require(admitted >= 233, "fewer than 233 admitted blocks");
    std::cout << "admitted 233 (117 train, 116 heldout)\n";
    return 0;
} catch (const std::exception &e) {
    std::cerr << e.what() << '\n';
    return 1;
}
