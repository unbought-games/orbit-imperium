#include <metal_stdlib>
using namespace metal;

// Distances are in layout points. A single nearest-path coordinate drives the
// hot tip, tapered wake and diffuse light through the trunk and both branches.
[[ stitchable ]] half4 wealthPulse(float2 p, half4 source, device const float *segments, int count,
                                  float2 origin, float radius, float2 worlds, float2 flight,
                                  float length, half4 tint, float phase) {
    // The ledger also contains text. Skip path sampling outside the lit area.
    float2 lower = min(origin - radius, min(worlds, flight)) - 14.0;
    float2 upper = max(origin + radius, max(worlds, flight)) + 14.0;
    if (any(p < lower) || any(p > upper)) return half4(0);

    float closest = 1e8, along = 0;
    for (int i = 0; i + 6 < count; i += 7) {
        float2 start(segments[i], segments[i + 1]);
        float2 delta(segments[i + 2], segments[i + 3]);
        float2 offset = p - start;
        float t = saturate(dot(offset, delta) * segments[i + 4]);
        float2 normal = offset - t * delta;
        float squared = dot(normal, normal);
        if (squared < closest) {
            closest = squared;
            along = segments[i + 5] + t * segments[i + 6];
        }
    }

    float d = sqrt(closest);
    float fromIcon = distance(p, origin);
    float fromPort = min(distance(p, worlds), distance(p, flight));
    float rail = 0.38 * (1 - smoothstep(0.35, 1.05, d));
    float port = 0.66 * (1 - smoothstep(0.9, 1.8, fromPort));
    float rim = 0.20 * (1 - smoothstep(0.25, 1.1, abs(fromIcon - radius * 0.88)));
    float light = max(max(rail, rim), port);
    float hot = 0;

    if (phase >= 0) {
        float charge = smoothstep(0.015, 0.18, phase) * (1 - smoothstep(0.18, 0.42, phase));
        float trail = clamp(length * 0.40, 14.0, 43.0);
        // Start just inside the icon. Let the tail clear the furthest endpoint.
        float travel = saturate((phase - 0.17) / 0.69);
        float head = mix(-3.0, length + trail * 1.35, travel);
        float behind = head - along;
        float wake = exp(-max(behind, 0.0) * 3.3 / trail) * smoothstep(-2.6, 0.2, behind);
        float tip = exp(-behind * behind / 10.0);
        float envelope = smoothstep(0.12, 0.20, phase) * (1 - smoothstep(0.78, 0.96, phase));
        float coreRadius = 0.48 + 1.25 * wake + 0.55 * tip;
        float core = (1 - smoothstep(coreRadius * 0.36, coreRadius + 0.65, d)) * (wake + tip * 0.8);
        float bloom = exp(-closest / (13.0 + 16.0 * tip)) * (wake * 0.58 + tip * 0.75);
        float arrival = envelope * (tip + 0.5 * wake) * exp(-fromPort * fromPort / 14.0);
        float haloOffset = (fromIcon - radius * 0.66) / 6.4;
        float rimOffset = (fromIcon - radius * (0.78 + 0.18 * charge)) / 1.1;
        float corona = exp(-haloOffset * haloOffset);
        float expandingRim = exp(-rimOffset * rimOffset);
        light += envelope * (core + bloom) + arrival + charge * (0.47 * corona + 0.53 * expandingRim);
        hot = saturate(envelope * (core * 0.65 + tip * exp(-closest / 2.7)) + arrival * 0.48);
    }

    half alpha = half(saturate(light)) * source.a;
    half3 color = mix(tint.rgb, half3(1.0h, 0.99h, 0.96h), half(hot * 0.83));
    return half4(color * alpha, alpha);
}
