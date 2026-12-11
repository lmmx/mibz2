#include "bzip_column.hpp"
#include <filesystem>

int main(int argc,char** argv) {
    std::cout<<"window,parsed_ordinal,magic_bit,crc,bwt_rows,output_bytes\n";
    for(int i=1;i<argc;++i) {
        std::ifstream file(argv[i],std::ios::binary);
        if(!file) return 1;
        std::vector<Byte> data((std::istreambuf_iterator<char>(file)),{});
        Reader in{data,0};
        std::uint64_t window=0;
        int ordinal=0;
        while(in.bit+48<data.size()*8) {
            window=((window<<1)|in.read(1))&0xffffffffffffULL;
            if(window!=0x314159265359ULL) continue;
            const auto bit=in.bit-48;
            Column c;
            try { c=unpack(in); }
            catch(Incomplete&) { break; }
            window=0;
            std::cout<<std::filesystem::path(argv[i]).filename().string()<<','<<ordinal++<<','
                     <<bit<<','<<c.crc<<','<<c.n<<','<<checked_bytes(c)<<'\n';
        }
    }
}
