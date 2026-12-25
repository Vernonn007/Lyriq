sampler2D Input : register(s0);
float4 C0 : register(c0);   // resX, resY, time, aspect (w/h)
float4 C1 : register(c1);   // bass, mid, treble, beat
float4 C2 : register(c2);   // colour A (rgb), energy (smoothed loudness 0..1)
float4 C3 : register(c3);   // colour B (rgb), param (rain amount / drive distance / ...)
float4 C4 : register(c4);   // colour C (rgb), param
float4 C5 : register(c5);   // dark tone (rgb), param

float hash12(float2 p) { float3 p3 = frac(float3(p.x, p.y, p.x) * 0.1031); p3 += dot(p3, p3.yzx + 33.33); return frac((p3.x + p3.y) * p3.z); }
float3 hash32(float2 p) { float3 p3 = frac(float3(p.x, p.y, p.x) * float3(0.1031, 0.1030, 0.0973)); p3 += dot(p3, p3.yxz + 33.33); return frac((p3.xxy + p3.yzz) * p3.zyx); }
float vnoise(float2 p)
{
    float2 i = floor(p), f = frac(p);
    float2 u = f * f * (3.0 - 2.0 * f);
    float a = hash12(i), b = hash12(i + float2(1, 0)), c = hash12(i + float2(0, 1)), d = hash12(i + float2(1, 1));
    return lerp(lerp(a, b, u.x), lerp(c, d, u.x), u.y);
}
// the cover, filling the screen without stretching (cropped like "fill")
float2 coverUv(float2 uv) { float2 c = uv - 0.5; if (C0.w > 1.0) c.y /= C0.w; else c.x *= C0.w; return c + 0.5; }
float3 coverAt(float2 uv) { return tex2Dlod(Input, float4(saturate(coverUv(uv)), 0, 0)).rgb; }
float lum(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }

