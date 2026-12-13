// Expose the BWT of single-block periodic fixtures to the independent Python check.
#include "bzip_column.hpp"
int main(int argc,char** argv) {
    for (int a=1;a<argc;++a) {
        std::ifstream file(argv[a],std::ios::binary);
        if (!file) return 2;
        std::vector<Byte> bytes((std::istreambuf_iterator<char>(file)),{});
        Reader in{bytes,0};
        // Four-byte bzip2 stream header followed by the six-byte block header.
        if (in.read(24)!=0x425a68) return 3;
        in.read(8);
        if (in.read(24)!=0x314159 || in.read(24)!=0x265359) return 4;
        auto c=unpack(in);
        std::cout<<c.n<<' '<<c.primary<<' '<<checked_bytes(c)<<' '<<c.runs.size()<<'\n';
        for (auto r:c.runs) std::cout<<r.source<<' '<<r.dest<<' '<<r.len<<' '<<r.symbol<<'\n';
    }
}
