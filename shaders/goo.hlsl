// Liquid lyrics: words and drops are drawn soft, then cut back to a hard edge at half strength, so whatever overlaps melts together.
sampler2D Input : register(s0);
float4 C0 : register(c0);   // one step of the blur, in x and y; how many steps to each side
float4 main(float2 uv : TEXCOORD0) : COLOR0
{
#if defined(SOFT)
    float s = 0.0, n = 0.0;
    [loop] for (int i = -9; i <= 9; i++) { float k = i / C0.z, w = exp(-k * k * 4.5); s += tex2Dlod(Input, float4(uv + C0.xy * i, 0, 0)).a * w; n += w; }
    return (s / n).xxxx;
#else
    float a = smoothstep(0.36, 0.56, tex2Dlod(Input, float4(uv, 0, 0)).a);
    return a.xxxx;
#endif
}
