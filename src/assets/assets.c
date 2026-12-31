// Puts the pictures and 3D models in the program itself, so that it's a single file.
// The numbers are the ones in assets.blood.
#include <stddef.h>
#include <string.h>

static const unsigned char file0[] = {
#embed "portals/spyros-adventure.glb"
};
static const unsigned char file1[] = {
#embed "bases/air.glb"
};
static const unsigned char file2[] = {
#embed "bases/earth.glb"
};
static const unsigned char file3[] = {
#embed "bases/fire.glb"
};
static const unsigned char file4[] = {
#embed "bases/life.glb"
};
static const unsigned char file5[] = {
#embed "bases/magic.glb"
};
static const unsigned char file6[] = {
#embed "bases/tech.glb"
};
static const unsigned char file7[] = {
#embed "bases/undead.glb"
};
static const unsigned char file8[] = {
#embed "bases/water.glb"
};
static const unsigned char file9[] = {
#embed "covers/spyros-adventure.jpg"
};
static const unsigned char file10[] = {
#embed "covers/giants.jpg"
};
static const unsigned char file11[] = {
#embed "covers/swap-force.jpg"
};
static const unsigned char file12[] = {
#embed "covers/trap-team.jpg"
};
static const unsigned char file13[] = {
#embed "covers/superchargers.jpg"
};
static const unsigned char file14[] = {
#embed "portals/original.webp"
};
static const unsigned char file15[] = {
#embed "portals/original-light.webp"
};
static const unsigned char file16[] = {
#embed "portals/swap-force.webp"
};
static const unsigned char file17[] = {
#embed "portals/swap-force-light.webp"
};
static const unsigned char file18[] = {
#embed "portals/trap-team.webp"
};
static const unsigned char file19[] = {
#embed "portals/trap-team-light.webp"
};
static const unsigned char file20[] = {
#embed "portals/superchargers.webp"
};
static const unsigned char file21[] = {
#embed "portals/superchargers-light.webp"
};

static const struct {
    const unsigned char *bytes;
    size_t size;
} files[] = {
    { file0, sizeof file0 },
    { file1, sizeof file1 },
    { file2, sizeof file2 },
    { file3, sizeof file3 },
    { file4, sizeof file4 },
    { file5, sizeof file5 },
    { file6, sizeof file6 },
    { file7, sizeof file7 },
    { file8, sizeof file8 },
    { file9, sizeof file9 },
    { file10, sizeof file10 },
    { file11, sizeof file11 },
    { file12, sizeof file12 },
    { file13, sizeof file13 },
    { file14, sizeof file14 },
    { file15, sizeof file15 },
    { file16, sizeof file16 },
    { file17, sizeof file17 },
    { file18, sizeof file18 },
    { file19, sizeof file19 },
    { file20, sizeof file20 },
    { file21, sizeof file21 },
};

size_t skylauncher_asset_size(unsigned index) {
    return index < sizeof files / sizeof files[0] ? files[index].size : 0;
}

void skylauncher_asset_copy(unsigned index, unsigned char *out, size_t size) {
    if (size <= skylauncher_asset_size(index)) memcpy(out, files[index].bytes, size);
}
