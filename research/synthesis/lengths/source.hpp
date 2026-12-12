#pragma once
#include "../anonymous/tape.hpp"
#include <map>
#include <set>
namespace codeword {
using namespace diag;
using std::string;
struct Tree {
    Huffman h;
    vector<int> lengths,codes;
    explicit Tree(vector<int> l):lengths(std::move(l)) {
        h.init(lengths);
        auto first=h.first;
        for(int j:lengths)codes.push_back(first[j]++);
    }
    int end() const{return int(lengths.size())-1;}
    template<class F> vector<int> decide(F fn) const {
        // Minimum prefix sufficient to know fn on every legal completion.
        // The used fixture trees are complete. Missing leaves on an
        // incomplete tree would need separate handling.
        vector<int> d(lengths.size(),0);
        for(int l=0;l<=end();++l) for(int r=l+1;r<=end();++r) {
            if(fn(l)==fn(r))continue;
            unsigned a=codes[l]<<(20-lengths[l]), b=codes[r]<<(20-lengths[r]);
            assert(a!=b);
            int k=__builtin_clz(a^b)-11;
            d[l]=std::max(d[l],k);d[r]=std::max(d[r],k);
        }
        return d;
    }
};
struct Block {
    Bytes b,alpha;
    int p;
    vector<int> which,code,pos; // begins and final end
    vector<Tree> trees;
    Block(const string& dir,int block) {
        auto path=stem(dir,block);
        b=file(path+".coded");
        Reader in{b,80};
        in.read(32);if(in.read(1))throw Incomplete{};
        p=in.read(24);
        unsigned used=in.read(16);
        for(int g=0;g<16;g++)if(used&(1u<<(15-g))){
            unsigned m=in.read(16);
            for(int i=0;i<16;i++)if(m&(1u<<(15-i)))alpha.push_back(16*g+i);
        }
        int k=alpha.size(),groups=in.read(3),selectors=in.read(15);
        vector<int> seq(groups);std::iota(seq.begin(),seq.end(),0);
        for(int i=0;i<selectors;i++) {
            int j=0;while(in.read(1))++j;
            which.push_back(seq.at(j));
            std::rotate(seq.begin(),seq.begin()+j,seq.begin()+j+1);
        }
        for(int i=0;i<groups;i++){
            int l=in.read(5);
            vector<int> lens;
            for(int j=0;j<k+2;j++) {
                while(in.read(1))l+=in.read(1)?-1:1;
                lens.push_back(l);
            }
            trees.emplace_back(std::move(lens));
        }
        pos.push_back(int(in.bit));
        for(int i=0;;i++){
            const Tree& t=trees.at(which.at(i/50));
            int s=t.h.read(in);
            code.push_back(s);pos.push_back(int(in.bit));
            assert(pos[i+1]-pos[i]==t.lengths[s]);
            if(s==k+1)break;
        }
        b.resize(b.size()+8);
        assert(code==anonq::Tape::load(path).a);
    }
    int prefix(int p,int k) const {
        uint32_t x;std::memcpy(&x,&b.at(p>>3),4);
        return (__builtin_bswap32(x)<<(p&7))>>(32-k);
    }
    template<class F> void runs(F fn) const {
        int n=code.size();
        for(int i=0,j;i<n;i=j) {
            j=i+50;while(j<n&&which[j/50]==which[i/50])j+=50;
            fn(trees[which[i/50]],i,std::min(n,j));
        }
    }
};
}
