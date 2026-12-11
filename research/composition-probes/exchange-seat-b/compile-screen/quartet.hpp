// The caller guarantees the body contains no separator. An optional separator
// can be a count after a quartet, but cannot complete a quartet in the body.
#include <emmintrin.h>

static bool quartet16(const char* p) {
    auto bytes = _mm_loadu_si128(reinterpret_cast<const __m128i*>(p));
    auto equal = _mm_cmpeq_epi8(bytes, _mm_srli_si128(bytes, 1));
    unsigned pairs = _mm_movemask_epi8(equal) & 0x7fff;
    return (pairs & (pairs >> 1) & (pairs >> 2)) != 0;
}

static bool has_quartet(const char* p, int n) {
    if (n < 16) {
        for (int i = 3; i < n; ++i)
            if (p[i] == p[i-1] && p[i] == p[i-2] && p[i] == p[i-3]) return true;
        return false;
    }
    for (int at = 0; at < n - 16; at += 13)
        if (quartet16(p + at)) return true;
    return quartet16(p + n - 16);
}
