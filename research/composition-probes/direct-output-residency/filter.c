// Lackey --trace-mem text on stdin -> u64 records (line << 2 | write), consecutive repeats of a
// line merged. Stops after LIMIT records (argv[1]). gcc -O2 -o filter filter.c
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
int main(int c, char **v) {
    uint64_t lim = strtoull(v[1], 0, 10), n = 0, prev = ~0ull;
    int pw = 0;
    static char b[256];
    setvbuf(stdin, 0, _IOFBF, 1 << 20); setvbuf(stdout, 0, _IOFBF, 1 << 20);
    while (fgets(b, sizeof b, stdin)) {
        if (b[0] != ' ' || (b[1] != 'L' && b[1] != 'S' && b[1] != 'M')) continue;
        char *e; uint64_t a = strtoull(b + 3, &e, 16);
        uint64_t s = strtoull(e + 1, 0, 10); int w = b[1] != 'L';
        for (uint64_t l = a >> 6; l <= (a + s - 1) >> 6; l++) {
            if (l == prev && (pw || !w)) continue;
            uint64_t r = l << 2 | w; prev = l; pw = w;
            fwrite(&r, 8, 1, stdout);
            if (++n == lim) { fflush(stdout); return 0; }
        }
    }
    return 0;
}
