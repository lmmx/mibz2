// Containers shared by the counted kernel and its uncounted audit driver.
// Pre-sized by the driver for trusted primitive blocks. No wire-format API.
#pragma once
#include <cstdint>
using U=std::uint32_t;
using B=std::uint8_t;
constexpr U tag=1u<<31, low=(1u<<29)-1, escape=(1u<<29)-(1u<<19), S=4096;
struct Entry { B v[16]; };
struct Cert {
    U src, size_lo, land_hi, original;
    U steps() const { return (size_lo>>20)|((land_hi>>18)<<12); }
    U span() const { return size_lo&0xfffff; }
    U land() const { return land_hi&0x3ffff; }
};
struct JobIR { U boundary, src, len; };
static_assert(sizeof(Cert)==16 && sizeof(JobIR)==12);
struct Segment {
    std::uint16_t map[256];
    JobIR* log;
    U length, count, end;
    alignas(32) B tail[S];
};
struct BlockIR {
    U m, bits, mask, anchors[16];
    U* e;
    const B* len;
    const Entry* dict;
    const B* spelling;
    Cert* log;
    U offers, used, jump_steps, dispatch;
    bool take;
    B* full;
    alignas(32) B active[4][S];
    Segment seg[16];
    B* decoded;
    U out, pending;
};
extern "C" {
    void prepare_ir(BlockIR*);
    void plain_ir(BlockIR*);
    void decisions_ir(BlockIR*);
    void tape_ir(BlockIR*);
    void assemble_ir(BlockIR*);
    void restore_ir(BlockIR*);
    extern unsigned long long ir_count, ir_extra[14];
}
