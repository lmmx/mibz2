struct Band { U z,n,h; };
struct ThinRun { U n,ch; };
struct Form {
 const U* source; const ThinRun* runs; U nb,nr,codes;
 Band* band; U* bottom; U* pos; B* labels; std::uint16_t* queue;
 U* pending; std::uint64_t* records;
 const U* widths; const U* node_order; U nn; U* first; U* many; bool route; U max_width;
 U next[257],incoming[256],ends[1024]; U used;
};
extern "C" void labels_ir(BlockIR*,Form*);
extern "C" bool bands_ir(BlockIR*,Form*);
extern "C" void bottom_ir(BlockIR*,Form*);
extern "C" void ordinary_ir(BlockIR*,Form*);
extern "C" void join_ir(BlockIR*,Form*);
extern "C" void route_ir(BlockIR*);
