// Independent census of OpenL16 visits and exact context choices.
// g++ -O3 -std=c++17 assembly_open_census.cpp -o census
// ./census <sorted .block files> > counts.tsv; ./census > synthetic.tsv
#include <algorithm>
#include <array>
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <iterator>
#include <map>
#include <random>
#include <stdexcept>
#include <string>
#include <vector>

using Bytes = std::vector<unsigned char>;
using Ints = std::vector<int>;
using Count = std::int64_t;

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

struct Rotations {
    Ints order, rank, lcp;
    Bytes last;
    bool primitive;

    explicit Rotations(const Bytes &word) {
        const int n = word.size();
        Ints count(std::max(256, n)), scratch(n), next(n);
        rank.resize(n);
        order.resize(n);
        for (int x : word) ++count[x];
        for (int i = 1; i < 256; ++i) count[i] += count[i-1];
        for (int i = n-1; i >= 0; --i) order[--count[word[i]]] = i;
        int classes = 0;
        for (int i = 0; i < n; ++i) {
            if (!i || word[order[i]] != word[order[i-1]]) ++classes;
            rank[order[i]] = classes-1;
        }
        for (int h = 1; h < n && classes < n; h *= 2) {
            std::fill(count.begin(), count.begin()+classes, 0);
            for (int i = 0; i < n; ++i) {
                int shifted = order[i]-h;
                scratch[i] = shifted < 0 ? shifted+n : shifted;
                ++count[rank[scratch[i]]];
            }
            for (int i = 1; i < classes; ++i) count[i] += count[i-1];
            for (int i = n-1; i >= 0; --i) order[--count[rank[scratch[i]]]] = scratch[i];
            classes = 0;
            for (int i = 0; i < n; ++i) {
                int x = order[i], y = i ? order[i-1] : x;
                if (!i || rank[x] != rank[y] ||
                    rank[(x+h) % n] != rank[(y+h) % n]) ++classes;
                next[x] = classes-1;
            }
            rank.swap(next);
        }
        primitive = classes == n;
        last.resize(n);
        for (int r = 0; r < n; ++r) last[r] = word[(order[r]+n-1)%n];
        if (!primitive) return;
        lcp.resize(n+1);
        Bytes twice(word);
        twice.insert(twice.end(), word.begin(), word.end());
        int common = 0;
        for (int i = 0; i < n; ++i) {
            int r = rank[i];
            if (!r) { common=0; continue; }
            int j = order[r-1];
            while (twice[i+common] == twice[j+common]) ++common;
            lcp[r] = common;
            if (common) --common;
        }
    }

    // answer[i] is the largest k allowing an alternative predecessor to word[i:i+k].
    // repeat[i] is the largest k with a second occurrence of that context.
    std::pair<Ints, Ints> depths() const {
        int n = order.size();
        Ints answer(n,-1), repeat(n,-1);
        for (int s = 0; s < n;) {
            int e = s+1;
            while (e<n && last[s] == last[e]) ++e;
            int common = (s>0) ? n : -1;
            for (int r=s; r<e; ++r) {
                common = std::min(common,lcp[r]);
                answer[order[r]] = common;
                repeat[order[r]] = std::max(r ? lcp[r] : -1, r+1<n ? lcp[r+1] : -1);
            }
            common = (e<n) ? n : -1;
            for (int r=e-1; r>=s; --r) {
                common = std::min(common,lcp[r+1]);
                answer[order[r]] = std::max(answer[order[r]],common);
            }
            s = e;
        }
        return {answer,repeat};
    }
};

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

struct Retained {
    Bytes visit;
    int records = 0;
    explicit Retained(const Rotations &r) : visit(r.order.size()) {
        int n = visit.size();
        for (int s=0; s<n;) {
            int e=s+1;
            while (e<n && r.last[s] == r.last[e]) ++e;
            records += (e-s+126)/127;
            if (e-s<=16) for (int j=s; j<e; ++j) visit[r.order[j]]=1;
            s=e;
        }
        visit[0]=1;
    }
};

struct Regions {
    Bytes reused;
    int short_hits = 0, repeated_unit_arcs = 0;
    bool declined=true;
    Regions(const Bytes &w, const Rotations &r) : reused(w.size()) {
        const int n=w.size();
        if (n<3) return;
        int best=0, anchor=-1;
        for (int s=0; s<n;) {
            int e=s+1;
            while (e<n && r.lcp[e]>=3) ++e;
            if (e-s>best) { best=e-s; anchor=r.order[s]; }
            s=e;
        }
        if (best<16 || best*200<n) return;
        declined=false;
        Ints starts;
        auto same_trigram = [&](int i) {
            return w[i]==w[anchor] && w[(i+1)%n]==w[(anchor+1)%n] &&
                   w[(i+2)%n]==w[(anchor+2)%n];
        };
        for (int i=0; i<n; ++i) if (same_trigram(i)) starts.push_back(i);
        require(int(starts.size())==best,"anchor size");
        Bytes twice(w);
        twice.insert(twice.end(),w.begin(),w.end());
        // Each word extends from one occurrence of the selected trigram up to the next.
        std::map<std::string,int> multiplicity;
        std::vector<std::string> arcs;
        for (int j=0; j<best; ++j) {
            int left=starts[j], right=j+1<best ? starts[j+1] : starts[0]+n;
            arcs.emplace_back(twice.begin()+left,twice.begin()+right);
            ++multiplicity[arcs.back()];
        }
        for (int j=0; j<best; ++j) {
            const int start=starts[j], len=arcs[j].size();
            if (len==1 && multiplicity[arcs[j]]>=2) ++repeated_unit_arcs;
            if (len>=2 && multiplicity[arcs[j]]>=2) {
                ++short_hits;
                std::fill(reused.begin()+start,reused.begin()+std::min(n,start+len),1);
            }
        }
    }
};

// [LF/forward, choice/repeat, skip/reused, nonvisit/visit] survival histograms.
using Cell = std::array<Count,16>;
struct Census {
    std::vector<Cell> depth;
    // For each direction, counts of adjacent retained starts whose entire intervening
    // segment, including both starts, lies in the residual. Index = first all-forced k.
    std::vector<std::array<Count,2>> segments;
    // Best symmetric difference attainable when a block chooses its own k.
    std::array<Count,2> best_errors{};
    std::array<int,2> accepted_blocks{};
    // [k=3,4,8][direction][distinct residual branching contexts, those visited]
    std::array<std::array<std::array<Count,2>,2>,3> vertices{};
    int blocks=0;
    Count size=0, hits=0, repeated_units=0, declines=0;
    void add(int d, int index) {
        if (d<0) return;
        if (int(depth.size())<=d) depth.resize(d+1);
        ++depth[d][index];
    }
    void collect(const Bytes &w, const Rotations &r, const Retained &retained,
                 const std::string &dump={}) {
        const int n=w.size();
        Regions region(w,r);
        if (!dump.empty()) {
            auto write=[&](const std::string &extension,const Bytes &data) {
                std::ofstream out(dump+extension,std::ios::binary);
                out.write(reinterpret_cast<const char *>(data.data()),data.size());
                require(bool(out),"dump failed");
            };
            write(".L",r.last);
            Bytes skip(n);
            for (int row=0;row<n;++row) skip[row]=!region.reused[r.order[row]];
            write(".skip",skip);
            std::ofstream(dump+".primary")<<r.rank[0]<<'\n';
        }
        ++blocks; size+=n; hits+=region.short_hits;
        repeated_units+=region.repeated_unit_arcs; declines+=region.declined;
        for (int direction=0; direction<2; ++direction) {
            Bytes rev;
            if (direction) rev.assign(w.rbegin(),w.rend());
            std::vector<Rotations> reversed;
            if (direction) reversed.emplace_back(rev);
            const Rotations &ordered=direction ? reversed.front() : r;
            auto pair=ordered.depths();
            std::vector<std::array<int,2>> branch_hist;
            int residual_visits=0;
            for (int i=0; i<n; ++i) {
                int j=(direction==0 || i==0) ? i : n-i;
                int group=direction*8+region.reused[i]*2+retained.visit[i];
                add(pair.first[j],group);
                add(pair.second[j],group+4);
                if (!region.reused[i]) {
                    residual_visits+=retained.visit[i];
                    int d=pair.first[j];
                    if (d>=0) {
                        if (int(branch_hist.size())<=d) branch_hist.resize(d+1);
                        ++branch_hist[d][retained.visit[i]];
                    }
                }
            }
            int miss=0,hit=0,best_error=residual_visits;
            bool accepted=false;
            for (int k=int(branch_hist.size())-1;k>=1;--k) {
                miss+=branch_hist[k][0];
                hit+=branch_hist[k][1];
                best_error=std::min(best_error,residual_visits-hit+miss);
                accepted=accepted || (hit>0 && 5*hit>=4*residual_visits && 5*hit>=4*(hit+miss));
            }
            best_errors[direction]+=best_error;
            accepted_blocks[direction]+=accepted;
            const int ks[]={3,4,8};
            for (int t=0;t<3;++t) {
                int k=ks[t];
                for (int start=0;start<n;) {
                    int end=start+1;
                    while (end<n && ordered.lcp[end]>=k) ++end;
                    if (pair.first[ordered.order[start]]>=k) {
                        bool residual=false,visited=false;
                        for (int row=start;row<end;++row) {
                            int pos=ordered.order[row];
                            if (direction && pos) pos=n-pos;
                            residual=residual || !region.reused[pos];
                            visited=visited || (!region.reused[pos] && retained.visit[pos]);
                        }
                        vertices[t][direction][0]+=residual;
                        vertices[t][direction][1]+=visited;
                    }
                    start=end;
                }
            }
            // Include the circular edge ending at the primary (offset n == 0).
            int maximum=-1; bool wholly_residual=true;
            for (int i=0;i<=n;++i) {
                int pos=i%n;
                int j=(direction==0 || pos==0) ? pos : n-pos;
                maximum=std::max(maximum,pair.first[j]);
                wholly_residual=wholly_residual && !region.reused[pos];
                if (retained.visit[pos]) {
                    if (i && wholly_residual) {
                        int k=maximum+1;
                        if (int(segments.size())<=k) segments.resize(k+1);
                        ++segments[k][direction];
                    }
                    maximum=pair.first[j]; wholly_residual=!region.reused[pos];
                }
            }
        }
    }
    void show(const std::string &name) const {
        std::cout<<"# "<<name<<" blocks "<<blocks<<" n "<<size<<" short_hits "<<hits<<"\n";
        std::cout<<"# declined "<<declines<<" repeated_unit_arcs "<<repeated_units<<"\n";
        std::cout<<"# adaptive "<<name<<" min_errors_LF "<<best_errors[0]<<" min_errors_forward "
                 <<best_errors[1]<<" accepted_blocks_LF "<<accepted_blocks[0]
                 <<" accepted_blocks_forward "<<accepted_blocks[1]<<"\n";
        for (int t=0;t<3;++t) {
            std::cout<<"# vertices "<<name<<" "<<std::array<int,3>{3,4,8}[t];
            for (auto direction:vertices[t]) for (auto count:direction) std::cout<<' '<<count;
            std::cout<<"\n";
        }
        for (int k=0;k<int(segments.size());++k) {
            if (segments[k][0] || segments[k][1])
                std::cout<<"# pair "<<name<<' '<<k<<' '<<segments[k][0]<<' '<<segments[k][1]<<"\n";
        }
        Cell total{};
        for (int k=int(depth.size())-1; k>=0; --k) {
            std::cout<<name<<'\t'<<k;
            for (size_t j=0;j<total.size();++j) {
                total[j]+=depth[k][j];
                std::cout<<'\t'<<total[j];
            }
            std::cout<<'\n';
        }
    }
};

void brute(const Bytes &w, const Rotations &r) {
    auto [branch,repeat]=r.depths();
    int n=w.size();
    for (int i=0; i<n; ++i) {
        int want=-1, want_repeat=-1;
        for (int j=0; j<n; ++j) if (i!=j) {
            int k=0;
            while (k<n && w[(i+k)%n]==w[(j+k)%n]) ++k;
            want_repeat=std::max(want_repeat,k);
            if (w[(i+n-1)%n]!=w[(j+n-1)%n]) want=std::max(want,k);
        }
        require(branch[i]==want && repeat[i]==want_repeat,"brute depths");
    }
}

int main(int argc, char **argv) {
    if (argc==1) {
        int checks=0;
        for (int n=2; n<=8; ++n) {
            int count=1;
            for (int j=0;j<n;++j) count*=3;
            for (int word=0; word<count; ++word) {
                Bytes w(n);
                int x=word;
                for (auto &byte:w) { byte=x%3; x/=3; }
                Rotations r(w);
                if (r.primitive) {brute(w,r); ++checks;}
            }
        }
        std::cout<<"# all primitive ternary words, n=2..8: "<<checks<<" direct checks\n";
        std::vector<std::pair<std::string,Bytes>> synthetic;
        Bytes distinct(128);
        for (int i=0;i<128;++i) distinct[i]=i;
        synthetic.emplace_back("distinct",distinct);
        std::mt19937 gen(20261206);
        Bytes records;
        for (int i=0;i<700;++i) {
            std::string row="Record: current entry ID-";
            if (i%4) row+=std::to_string(gen()%10000000);
            else row+="shared";
            row+=".\n";
            records.insert(records.end(),row.begin(),row.end());
        }
        synthetic.emplace_back("records",records);
        for (auto &[name,w] : synthetic) {
            Rotations r(w);
            require(r.primitive,"primitive synthetic");
            Retained retained(r);
            Census c;
            c.collect(w,r,retained);
            c.show(name);
            std::cout<<"# "<<name<<" records127 "<<retained.records<<"\n";
        }
        return 0;
    }
    Census heldout;
    std::vector<std::string> admitted_names;
    std::string dump_prefix;
    bool dump_all=std::string(argv[1])=="--dump-all";
    if (dump_all || std::string(argv[1])=="--dump") {
        require(argc>=4,"--dump needs directory and blocks");
        std::filesystem::create_directories(argv[2]);
        dump_prefix=std::string(argv[2])+"/";
        argc-=2; argv+=2;
    }
    int admitted=0;
    for (int i=1;i<argc;++i) {
        std::ifstream f(argv[i],std::ios::binary);
        unsigned char head[4]{};
        f.read(reinterpret_cast<char*>(head),4);
        require(bool(f),"cannot read block header");
        int primary=head[0]+(head[1]<<8)+(head[2]<<16)+(head[3]<<24);
        Bytes decoded((std::istreambuf_iterator<char>(f)),{});
        Bytes w=rle1(decoded);
        const int n=w.size();
        Rotations r(w);
        std::filesystem::path compressed(argv[i]);
        require(original_column(compressed.replace_extension(".coded"),primary,n)==r.last,
                "BWT from reconstructed text differs from the stream");
        Retained s(r);
        if (r.primitive) require(r.rank[0]==primary,"stored primary differs");
        if (s.records*64<n || s.records*100>=n*21 || n>900000) continue;
        if (++admitted<=117) continue;
        admitted_names.push_back(std::filesystem::path(argv[i]).filename().string());
        require(r.primitive,"nonprimitive held-out");
        std::string path;
        if (!dump_prefix.empty() && (dump_all || admitted<=120))
            path=dump_prefix+std::to_string(admitted-118);
        heldout.collect(w,r,s,path);
    }
    require(argc==432 && admitted==233 && heldout.blocks==116 && heldout.size==104398845,
            "corpus/block admission mismatch");
    std::cout<<"# heldout IDs";
    for (const auto &name:admitted_names) std::cout<<' '<<name;
    std::cout<<"\n";
    heldout.show("heldout");
}
