// Build suffix-return packets from prefix runs and whole-letter counts.
// c++ -O3 -std=c++17 suffix_queue_bundles.cpp -o bundles
// ./bundles audit DUMP_DIR [blocks]   or   ./bundles probe DUMP_DIR/0.L
#include <algorithm>
#include <array>
#include <chrono>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <numeric>
#include <stdexcept>
#include <string>
#include <vector>

using Bytes = std::vector<unsigned char>;
using Histogram = std::array<int, 256>;

void require(bool ok, const char *why) {
    if (!ok) throw std::runtime_error(why);
}

Bytes read_column(const std::filesystem::path &path) {
    std::ifstream file(path, std::ios::binary);
    require(file.good(), "cannot open column");
    Bytes column((std::istreambuf_iterator<char>(file)), {});
    require(!column.empty() && column.size() <= 900000, "expected one bzip2 block");
    return column;
}

struct Run { int byte, width; };
struct Input {
    int cut;
    Histogram counts{};
    std::vector<Run> prefix;
};

Input prepare(const Bytes &column) {
    Input input{int(column.size()/2), {}, {}};
    for (auto c : column) ++input.counts[c];
    for (int i = 0; i < input.cut; ++i) {
        if (i == 0 || column[i] != column[i-1]) input.prefix.push_back({column[i], 0});
        ++input.prefix.back().width;
    }
    return input;
}

struct Strip { int end, displacement, byte; };
struct Packet {
    int width, exit, offset, size;
    bool operator==(const Packet &p) const {
        return width==p.width && exit==p.exit && offset==p.offset && size==p.size;
    }
};
struct Product {
    std::array<std::vector<Packet>, 256> queues;
    Bytes spellings;
    long long visits = 0;
    bool operator==(const Product &other) const {
        return queues==other.queues && spellings==other.spellings && visits==other.visits;
    }
};

template<int stride>
Product build(const Input &input) {
    Histogram base{};
    std::exclusive_scan(input.counts.begin(), input.counts.end(), base.begin(), 0);
    Histogram cursor = base;
    std::vector<Strip> strips;
    strips.reserve(input.prefix.size());
    int at = 0;
    for (auto run : input.prefix) {
        strips.push_back({at + run.width, cursor[run.byte] - at, run.byte});
        cursor[run.byte] += run.width;
        at += run.width;
    }
    require(at==input.cut, "prefix does not tile the cut");
    std::vector<int> directory;
    directory.reserve((at+stride-1)/stride+1);
    int s = 0;
    for (int i = 0; i < at; i += stride) {
        while (strips[s].end <= i) ++s;
        directory.push_back(s);
    }
    directory.push_back(int(strips.size()));
    Product out;
    for (int c = 0; c < 256; ++c) {
        int stop = std::min(input.cut, base[c] + input.counts[c]);
        for (int first = cursor[c]; first < stop;) {
            int width = stop-first, x = first;
            int offset = int(out.spellings.size());
            out.spellings.push_back(static_cast<unsigned char>(c));
            while (x < input.cut) {
                int index = directory[x/stride];
                if constexpr (stride != 1) {
                    int high = std::min(int(strips.size()), directory[x/stride+1]+1);
                    auto it = std::upper_bound(strips.begin()+index, strips.begin()+high, x,
                        [](int row, const Strip &strip) {return row < strip.end;});
                    index = int(it-strips.begin());
                }
                const auto strip = strips[index];
                width = std::min(width, strip.end-x);
                out.spellings.push_back(static_cast<unsigned char>(strip.byte));
                x += strip.displacement;
                ++out.visits;
            }
            std::reverse(out.spellings.begin()+offset, out.spellings.end());
            out.queues[c].push_back({width, x, offset, int(out.spellings.size())-offset});
            first += width;
        }
    }
    return out;
}

struct Audit { long long packets=0, crossings=0, refined_runs=0; };

// Dense reference only here. Replay the suffix, audit every lane's literal
// bytes and endpoint in the full LF, and stable-rank the exit-interval names.
Audit audit(const Bytes &column, const Input &input, const Product &product) {
    Histogram base{};
    std::exclusive_scan(input.counts.begin(), input.counts.end(), base.begin(), 0);
    Histogram cursor = base, tails{}, next_packet{}, lane{};
    std::vector<int> lf(column.size()), last, exits;
    for (int i = 0; i < int(column.size()); ++i) lf[i]=cursor[column[i]]++;
    Audit result;
    for (int c=0;c<256;++c) {
        for (auto p : product.queues[c]) {
            require(p.width>0 && p.size>1, "empty packet");
            ++result.packets;
            result.crossings+=p.width;
        }
    }
    for (int i=input.cut; i<int(column.size()); ++i) {
        int c=column[i], x=lf[i], id=x;
        if (next_packet[c] < int(product.queues[c].size())) {
            const auto p=product.queues[c][next_packet[c]];
            require(x < input.cut && column[i]==product.spellings[p.offset+p.size-1],
                    "bad entrance or last byte");
            for (int j=p.size-2; j>=0; --j) {
                require(x<input.cut && column[x]==product.spellings[p.offset+j], "wrong interior");
                x=lf[x];
            }
            require(x==p.exit+lane[c] && x>=input.cut, "wrong exit");
            id=p.exit;
            if (++lane[c]==p.width) {lane[c]=0; ++next_packet[c];}
        } else {
            require(x>=input.cut, "missing packet");
            if (tails[c]==0) tails[c]=x+1;
            id=tails[c]-1;
        }
        if (last.empty() || last.back()!=id) ++result.refined_runs;
        last.push_back(id);
        exits.push_back(x);
    }
    for (int c=0;c<256;++c)
        require(lane[c]==0 && next_packet[c]==int(product.queues[c].size()), "unconsumed packet");
    // Each tag is the start of its destination interval in absolute S rows.
    std::vector<int> occurrences(column.size());
    for (size_t i=0;i<last.size();++i)
        require(last[i]+occurrences[last[i]]++==exits[i], "unstable refined tag");
    int sum=input.cut;
    for (int id=input.cut;id<int(column.size());++id) if (occurrences[id]) {
        require(sum==id, "overlap or gap between tag intervals");
        sum+=occurrences[id];
    }
    require(sum==int(column.size()), "incomplete tag alphabet");
    return result;
}

template<int stride>
long long sample(const Input &input, const Product &expected) {
    const auto start=std::chrono::steady_clock::now();
    auto actual=build<stride>(input);
    const auto stop=std::chrono::steady_clock::now();
    require(actual==expected, "lookup arms returned different packets");
    return std::chrono::duration_cast<std::chrono::nanoseconds>(stop-start).count();
}

int main(int argc, char **argv) try {
    if (argc==3 && std::string(argv[1])=="probe") {
        const auto column=read_column(argv[2]);
        const auto input=prepare(column);
        const auto expected=build<256>(input);
        require(build<1>(input)==expected, "warmups differ");
        audit(column,input,expected);
        std::cout<<"pair\tfirst\tpage_ns\tdense_ns\n";
        for (int i=0;i<9;++i) {
            long long page, dense;
            if (i%2==0) {page=sample<256>(input,expected); dense=sample<1>(input,expected);}
            else {dense=sample<1>(input,expected); page=sample<256>(input,expected);}
            std::cout<<i+1<<'\t'<<(i%2==0?"page":"dense")<<'\t'<<page<<'\t'<<dense<<'\n';
        }
        return 0;
    }
    require((argc==3 || argc==4) && std::string(argv[1])=="audit",
            "usage: audit DUMP_DIR [blocks] | probe COLUMN");
    int blocks=argc==4?std::stoi(argv[3]):116;
    require(blocks>0,"empty census");
    std::array<long long,6> total{};
    std::cout<<"block\tprefix_runs\tcrossings\tpackets\tstrip_visits\tspelling_bytes\trefined_runs\n";
    for (int b=0;b<blocks;++b) {
        auto column=read_column(std::filesystem::path(argv[2])/(std::to_string(b)+".L"));
        auto input=prepare(column);
        auto product=build<256>(input);
        require(product==build<1>(input), "lookup arms differ");
        auto a=audit(column,input,product);
        std::array<long long,6> row={static_cast<long long>(input.prefix.size()), a.crossings,
            a.packets, product.visits, static_cast<long long>(product.spellings.size()), a.refined_runs};
        std::cout<<b;
        for (size_t j=0;j<row.size();++j) {std::cout<<'\t'<<row[j]; total[j]+=row[j];}
        std::cout<<'\n';
    }
    std::cout<<"total";
    for (auto count : total) std::cout<<'\t'<<count;
    std::cout<<'\n';
    return 0;
} catch (const std::exception &e) {
    std::cerr<<e.what()<<'\n';
    return 1;
}
