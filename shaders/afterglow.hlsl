// Afterglow: the cover bathed in the last light of a sunset. The cover is graded into a warm gradient made from its own
// colours (the first at the top, the second through the middle, the third at the bottom), with its picture still showing
// through, sharp in the middle and soft where it runs out to the sides (Input = the cover, blurred; Aux = the cover, sharp).
// Big soft pools of light drift across it and swell with the bass, light leaks in from the top edge, and the whole thing
// warps very slowly like heat over a road. It never zooms or bumps: the beat only lifts the light.
sampler2D Aux : register(s1);
float4 C6 : register(c6);

float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    float t = C0.z;
    float bass = C1.x, treb = C1.z, beat = C1.w, en = C2.w;

    // a slow warp, like heat over a road
    float2 wv = float2(vnoise(uv * 2.3 + float2(t * 0.045, 0.0)), vnoise(uv * 2.3 + float2(7.3, t * 0.055))) - 0.5;

    // the soft cover fills the window; the sharp cover sits in the middle, fitting inside it, feathered at its edges
    float3 soft = coverAt(uv + wv * 0.035);
    float2 p = uv - 0.5;
    if (C0.w > 1.0) p.x *= C0.w; else p.y /= C0.w;
    p = p * 1.04 + 0.5 + wv * 0.012;
    float3 sharp = tex2Dlod(Aux, float4(saturate(p), 0, 0)).rgb;
    float2 q = abs(p - 0.5);
    float inside = 1.0 - smoothstep(0.36, 0.5, max(q.x, q.y));

    // the sunset: A at the top, B through the middle, C at the bottom (shifting a little with the music)
    float y = saturate(uv.y + wv.x * 0.22 + bass * 0.03);
    float3 ramp = lerp(lerp(C2.rgb, C3.rgb, saturate(y * 2.0)), C4.rgb, saturate(y * 2.0 - 1.0));
    // calmer colour: the cover's palette is pulled a good way towards grey, so it reads as dusk and not as neon
    float rg = lum(ramp); ramp = lerp(float3(rg, rg, rg), ramp, 0.62) * 0.88;
    // the enlarged blurred cover turns small dark details (wheels, shadows on a white cover) into heavy dark smudges at the sides:
    // where the soft cover is dark, let the sunset colour through instead
    soft = lerp(soft, ramp * 0.85, saturate((0.5 - lum(soft)) * 1.6) * 0.8);
    float3 baseCol = lerp(soft, sharp, inside * 0.92 * (1.0 - C5.w));
    float L = lum(baseCol);
    float3 graded = ramp * (0.16 + 0.95 * L);
    // a bright (white) cover keeps more of its own whiteness instead of being dyed all over
    float gm = 0.42 * (1.0 - 0.55 * smoothstep(0.62, 0.92, L));
    float3 col = lerp(baseCol * 1.05, graded, gm);

    // richer, a little contrast
    float g = lum(col);
    col = lerp(float3(g, g, g), col, 1.05);
    col = (col - 0.5) * 1.0 + 0.5;
    col *= 0.82;

    // pools of light, drifting, swelling with the bass and swelling again on every beat
    float2 asp = float2(C0.w, 1.0);
    float2 b1 = float2(0.22 + 0.16 * sin(t * 0.11), 0.32 + 0.10 * cos(t * 0.15));
    float2 b2 = float2(0.78 + 0.12 * cos(t * 0.09), 0.62 + 0.12 * sin(t * 0.13));
    float2 b3 = float2(0.50 + 0.20 * sin(t * 0.07 + 2.0), 0.88 + 0.05 * cos(t * 0.17));
    float d1 = length((uv - b1) * asp), d2 = length((uv - b2) * asp), d3 = length((uv - b3) * asp);
    float swell = 0.05 + 0.07 * bass + 0.03 * en + 0.03 * beat;
    float3 add = C2.rgb * exp(-d1 * d1 * 5.0) * swell * 0.4;
    add += C3.rgb * exp(-d2 * d2 * 4.0) * swell * 0.35;
    add += C4.rgb * exp(-d3 * d3 * 6.0) * swell * 0.3;
    // light leaking in from the top edge, a soft swell on the beat
    add += C2.rgb * pow(saturate(1.0 - uv.y), 3.0) * (0.04 + 0.015 * beat + 0.01 * en);
    // a faint shimmer on the highs
    add += 0.012 * treb * (vnoise(uv * 38.0 + t * 0.8) - 0.5);

    // a gentle vignette and the dark tone pulling the corners in
    float2 v = uv - 0.5;
    float vg = saturate(dot(v, v) * 1.5);
    float3 body = col + add;
    body = lerp(body, C5.rgb * 0.5, vg * 0.55);
    body *= 1.0 - vg * 0.45;

    // With an animated cover playing, its video sits under this (C5.w = 1, C6.xy = its half size on the screen): over the video
    // the sunset is only a see-through wash with the light pools on top, so the video plays through it; round it, the grading is solid
    float2 hq = abs(uv - 0.5) / max(C6.xy, float2(0.001, 0.001));
    float m = (1.0 - smoothstep(0.50, 1.0, max(hq.x, hq.y))) * C5.w;      // 1 in the middle of the video, 0 at its edge: it sinks into the background
    float3 over = ramp * 0.20 + add * 0.5;
    float3 outc = lerp(body, over, m);

    // and a trace of film grain so the gradient never bands
    outc += (hash12(uv * C0.xy + frac(t)) - 0.5) * 0.018;
    return float4(saturate(outc), lerp(1.0, 0.46, m));
}
