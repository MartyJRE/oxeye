// Thin wrapper so Rust never has to mirror cubiomes' version-dependent Generator layout.
#include <stdlib.h>

#include "finders.h"
#include "generator.h"

static int mc_from_code(int code)
{
    switch (code)
    {
    case 116: return MC_1_16_1;
    case 117: return MC_1_17_1;
    case 118: return MC_1_18_2;
    case 119: return MC_1_19_4;
    case 120: return MC_1_20_6;
    case 121: return MC_1_21_1;
    case 1214: return MC_1_21_WD;
    default: return -1;
    }
}

// Writes up to `count` strongholds in generation order: the accurate staircase block position (chunk * 16 + 4,
// after the biome check) and the ring position before the biome check (chunk * 16 + 8). Returns how many were
// written, or -1 for an unknown version.
int seedtest_strongholds(int version_code, uint64_t seed, int count, int *staircase_xz, int *approx_xz)
{
    int mc = mc_from_code(version_code);
    if (mc < 0)
        return -1;
    Generator *g = (Generator *) malloc(sizeof(Generator));
    if (!g)
        return -1;
    setupGenerator(g, mc, 0);
    applySeed(g, DIM_OVERWORLD, seed);
    StrongholdIter sh;
    initFirstStronghold(&sh, mc, seed);
    int n = 0;
    while (n < count)
    {
        approx_xz[2 * n] = sh.nextapprox.x;
        approx_xz[2 * n + 1] = sh.nextapprox.z;
        int remaining = nextStronghold(&sh, g);
        staircase_xz[2 * n] = sh.pos.x;
        staircase_xz[2 * n + 1] = sh.pos.z;
        n++;
        if (remaining <= 0)
            break;
    }
    free(g);
    return n;
}

// cubiomes' estimateSpawn (the first biome search, without the grass-block refinement).
int seedtest_estimate_spawn(int version_code, uint64_t seed, int *x, int *z)
{
    int mc = mc_from_code(version_code);
    if (mc < 0)
        return -1;
    Generator *g = (Generator *) malloc(sizeof(Generator));
    if (!g)
        return -1;
    setupGenerator(g, mc, 0);
    applySeed(g, DIM_OVERWORLD, seed);
    Pos p = estimateSpawn(g, NULL);
    *x = p.x;
    *z = p.z;
    free(g);
    return 0;
}
