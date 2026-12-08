#include "monocypher.c"

int vale_ed25519_on_curve(const uint8_t point[32])
{
    ge p;
    return ge_frombytes_neg_vartime(&p, point) == 0;
}
