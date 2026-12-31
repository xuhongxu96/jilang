#include <metal_stdlib>
using namespace metal;

// BT.709, limited range. One thread handles a block of 2 × 2 pixels and writes
// four luma values and one interleaved chroma pair (NV12).
kernel void nv12(texture2d<float, access::read> source [[texture(0)]],
                 device uchar *target [[buffer(0)]],
                 uint2 block [[thread_position_in_grid]]) {
    const uint width = source.get_width(), height = source.get_height();
    const float3 weights = float3(0.2126, 0.7152, 0.0722);
    float3 sum = 0;
    for (uint i = 0; i < 4; i++) {
        const uint2 at = block * 2 + uint2(i & 1, i >> 1);
        const float3 color = source.read(at).rgb;
        sum += color;
        target[at.y * width + at.x] = uchar(16.0 + 219.0 * dot(color, weights) + 0.5);
    }
    const float3 color = sum / 4;
    const float luma = dot(color, weights);
    device uchar *chroma = target + width * height + block.y * width + block.x * 2;
    chroma[0] = uchar(128.0 + 224.0 * (color.b - luma) / 1.8556 + 0.5);
    chroma[1] = uchar(128.0 + 224.0 * (color.r - luma) / 1.5748 + 0.5);
}
