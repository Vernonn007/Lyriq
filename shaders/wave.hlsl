// The cover riding on Light flow's wave: where the light is brightest in each column (TRACE), that curve calmed down (CALM), and the
// cover bent along it (WARP).
sampler2D Input : register(s0);
sampler2D Aux : register(s1);
float4 C0 : register(c0);   // the cover's place in the window: x, y, w, h (with room above and below)

float4 main(float2 uv : TEXCOORD0) : COLOR0
{
#if defined(TRACE)
    float l[32]; float lo = 9.0, hi = 0.0;
    [unroll] for (int i = 0; i < 32; i++) { l[i] = dot(tex2Dlod(Input, float4(C0.x + uv.x * C0.z, C0.y + (i + 0.5) / 32.0 * C0.w, 0, 0)).rgb, float3(0.30, 0.59, 0.11)); lo = min(lo, l[i]); hi = max(hi, l[i]); }
    float cut = lo + 0.45 * (hi - lo), sw = 0.0, sy = 0.0;
    [unroll] for (int j = 0; j < 32; j++) { float w = max(l[j] - cut, 0.0); w *= w; sw += w; sy += w * (j + 0.5) / 32.0; }
    float has = step(0.024, hi - lo);
    return float4(sw > 1e-7 ? sy / sw : 0.5, saturate((hi - lo) / 0.353) * has, 0, 1);
#elif defined(CALM)
    float2 a = 0.0; float sw = 0.0, sy = 0.0;
    [unroll] for (int i = -10; i <= 10; i++) a += tex2Dlod(Input, float4(uv.x + i / 96.0, 0.5, 0, 0)).rg / 21.0;
    [unroll] for (int j = 0; j < 48; j++) { float2 q = tex2Dlod(Input, float4((j + 0.5) / 48.0, 0.5, 0, 0)).rg; sw += q.y; sy += q.x * q.y; }
    float mid = sw > 1e-3 ? sy / sw : 0.5;
    float d = clamp((a.x - mid) * 1.44 * 0.20 * a.y, -0.05, 0.05);          // in cover heights
    return float4(a.x, d * 10.0 + 0.5, 0, 1);
#else
    float2 q = tex2Dlod(Input, float4(uv.x, 0.5, 0, 0)).rg;
    float y = uv.y * 1.44 - 0.22, e = (uv.y - q.x) * 1.44 / 0.22;
    float sy = y - (q.y - 0.5) * 0.1 * exp(-e * e);
    if (y < 0.0 || y > 1.0) { if (sy < 0.0 || sy > 1.0) return float4(0, 0, 0, 0); }
    return float4(tex2Dlod(Aux, float4(uv.x, saturate(sy), 0, 0)).rgb, 1.0);
#endif
}
