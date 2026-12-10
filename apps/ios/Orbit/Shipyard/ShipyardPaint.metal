#include <metal_stdlib>
using namespace metal;

// Matches finish-decal-v1. The response maps store a 16-bit diffuse coefficient
// in RG. Their declared reference pigment is subtracted in linear light so the
// highlights, chipped paint, unpainted glass and seams in the source survive.
struct PaintParameters {
    float4 primary, accent, referencePrimary, referenceAccent;
    float4 decal; // opacity, illumination floor, ceiling, number of projections
};

float3 fromSRGB(float3 c) {
    return select(pow((c + 0.055f) / 1.055f, float3(2.4f)), c / 12.92f, c <= 0.04045f);
}
float3 toSRGB(float3 c) {
    c = saturate(c);
    return select(1.055f * pow(c, float3(1.0f / 2.4f)) - 0.055f, 12.92f * c, c <= 0.0031308f);
}
float response(float2 rg) { return dot(rg, float2(256, 1)) * (255.0f * 5.0f / 65535.0f); }

kernel void shipyardPaint(texture2d<float, access::read> hull [[texture(0)]],
                          texture2d<float, access::read> material [[texture(1)]],
                          texture2d<float, access::read> lighting [[texture(2)]],
                          texture2d<float, access::read> receiver [[texture(3)]],
                          texture2d<float, access::read> decalLighting [[texture(4)]],
                          texture2d<float> insignia [[texture(5)]],
                          texture2d<float, access::write> result [[texture(6)]],
                          constant PaintParameters &p [[buffer(0)]],
                          constant float3x3 *projection [[buffer(1)]],
                          uint2 pos [[thread_position_in_grid]]) {
    if (pos.x >= hull.get_width() || pos.y >= hull.get_height()) return;
    float4 src = hull.read(pos);
    float3 s = fromSRGB(src.rgb);
    float4 mask = material.read(pos);
    const float3 luma = float3(.2126, .7152, .0722);
    float3 a = p.primary.rgb + max(0.0f, .006f - dot(p.primary.rgb, luma));
    float3 target = mix(a, p.accent.rgb, mask.g);
    float3 ref = mix(p.referencePrimary.rgb, p.referenceAccent.rgb, mask.g);
    float3 painted = s + response(lighting.read(pos).rg) * (target - ref);
    float brighter = max(0.f,(dot(target,luma)-dot(ref,luma))/max(.00001f,1-dot(ref,luma)));
    float peak = max3(painted.r,painted.g,painted.b);
    if (peak > .72 && brighter > 0) {
        float compressed = .72 + .28 * (1 - exp(-(peak-.72)/.28));
        painted *= 1-brighter+brighter*compressed/peak;
    }
    float3 color = mix(s,max(painted,0.f),src.a >= 16.f/255 ? mask.a : 0);
    float coverage = receiver.read(pos).a * p.decal.x;
    constexpr sampler smooth(coord::normalized, address::clamp_to_zero, filter::linear);
    if (coverage > 0 && src.a > 0) {
        for (int i=0;i<int(p.decal.w);i++) {
            float3 q = projection[i] * float3(float2(pos)+.5,1);
            float2 uv = q.xy / q.z;
            if (all(uv >= 0) && all(uv <= 1)) {
                float4 ink = insignia.sample(smooth,uv);
                float gain = clamp(response(decalLighting.read(pos).rg),p.decal.y,p.decal.z);
                color = mix(color,fromSRGB(ink.rgb / max(ink.a, 0.0001f)) * gain,ink.a * coverage);
            }
        }
    }
    result.write(float4(toSRGB(color) * src.a,src.a),pos);
}

// A single pass from the inspection lamp after a new coat is visible. Its
// reflection is confined to opaque artwork, leaving the typography and dock still.
[[ stitchable ]] half4 shipyardInspectionLight(float2 position, half4 color, float width, float progress) {
    if (progress >= 1 || progress <= 0 || color.a <= 0) return color;
    float across = (position.x + position.y * .29) / max(1.f, width);
    float distance = (across - mix(-.2f,1.5f,progress)) / .095f;
    float strength = exp(-distance * distance) * sin(progress * M_PI_F);
    float luma = dot(float3(color.rgb),float3(.21,.72,.07));
    return half4(half3(min(float3(color.rgb) + strength * (.06 + .3*luma) * float(color.a) * float3(.88,.94,1),float(color.a))),color.a);
}
