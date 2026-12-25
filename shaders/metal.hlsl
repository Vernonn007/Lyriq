// Liquid metal, in steps: soft copies of a shape at several widths, then the metal's look read from how those slope.
sampler2D A : register(s0);
sampler2D B : register(s1);
sampler2D C : register(s2);
sampler2D D : register(s3);
sampler2D L : register(s4);
float4 K0 : register(c0);
float4 K1 : register(c1);
float4 K2 : register(c2);
float4 K3 : register(c3);
float4 K4 : register(c4);
float4 K5 : register(c5);
float4 K6 : register(c6);
float sm(float x) { x = saturate(x); return x * x * (3.0 - 2.0 * x); }
float a1A(float2 uv) { return tex2Dlod(A, float4(uv, 0, 0)).r; }
float a1B(float2 uv) { return tex2Dlod(B, float4(uv, 0, 0)).r; }
float a1C(float2 uv) { return tex2Dlod(C, float4(uv, 0, 0)).r; }
float a1D(float2 uv) { return tex2Dlod(D, float4(uv, 0, 0)).r; }
float3 metal(float u) { float x = frac(u); float3 p = tex2Dlod(L, float4(x, K0.z, 0, 0)).rgb; float3 q = tex2Dlod(L, float4(x, K0.w, 0, 0)).rgb; return lerp(p, q, K1.w); }

#if defined(SOFT)
// K0: one step, how many steps to each side, how to read what comes in: 0 as it is, 1 a field of drops, 2 a mask's alpha, 3 blurred lumps
float pre(float4 v) { return K0.w < 0.5 ? v.r : K0.w < 1.5 ? sm((v.r - 0.22) / 0.26) : K0.w < 2.5 ? v.a : saturate((v.r - 0.28) * 3.0); }
float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    float s = 0.0, n = 0.0;
    [loop] for (int i = -10; i <= 10; i++) { if (abs(i) > K0.z) continue; float k = i / K1.x, w = exp(-0.5 * k * k); s += pre(tex2Dlod(A, float4(uv + K0.xy * i, 0, 0))) * w; n += w; }
    return (s / n).xxxx;
}

#elif defined(FLOW)
// K0: size, the two metals' rows; K1: the blur scale, time, 0, how far from one metal to the other
float2 slopeB(float2 uv, float2 e) { return float2(a1B(uv + float2(e.x, 0)) - a1B(uv - float2(e.x, 0)), a1B(uv + float2(0, e.y)) - a1B(uv - float2(0, e.y))); }
float2 slopeC(float2 uv, float2 e) { return float2(a1C(uv + float2(e.x, 0)) - a1C(uv - float2(e.x, 0)), a1C(uv + float2(0, e.y)) - a1C(uv - float2(0, e.y))); }
float2 slopeD(float2 uv, float2 e) { return float2(a1D(uv + float2(e.x, 0)) - a1D(uv - float2(e.x, 0)), a1D(uv + float2(0, e.y)) - a1D(uv - float2(0, e.y))); }
float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    float af = sm((a1A(uv) - 0.16) / 0.44);
    if (af <= 0.003) return 0;
    float2 e = 1.0 / K0.xy, q = uv * K0.xy;
    float h1 = a1B(uv), h2 = a1C(uv), h3 = a1D(uv);
    float2 s = (slopeB(uv, e) * 3.2 + slopeC(uv, e * 2.0) * 7.5 + slopeD(uv, e * 4.0) * 11.5) * K1.x;
    float mag = length(s);
    s /= mag + 0.30;
    float u = 0.5 - s.x * 0.52 - s.y * 0.72 + (h3 - 0.5) * 0.34 + K1.y * 0.05 + 0.07 * sin(q.x * 0.04 + K1.y * 0.9 + h2 * 2.0) + 0.06 * sin(q.y * 0.052 - K1.y * 0.7 + h1 * 3.0);
    float sp = saturate(-(s.x * 0.55 + s.y * 0.80) - 0.30);
    float3 c = lerp(metal(u) * (0.72 + 0.28 * saturate(mag)), 1.0, sp * sp * sp * 0.95);
    return float4(c * af, af);
}

#elif defined(MAP)
// a phrase's height, lumps and their height, turned into where each spot looks in the metal's surroundings
float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    float2 e = 1.0 / K0.xy, x = float2(e.x, 0), y = float2(0, e.y);
    float h = a1A(uv), b = a1C(uv);
    float2 n = float2(a1A(uv + x) - a1A(uv - x), a1A(uv + y) - a1A(uv - y));
    float2 m = float2(a1C(uv + x) - a1C(uv - x), a1C(uv + y) - a1C(uv - y));
    return float4(0.5 + n.y * 3.2 + n.x * 1.1 + h * 0.4, 0.5 + m.y * 2.4 + m.x * 0.9 + b * 0.5, h, saturate((a1B(uv) - 0.28) * 3.0));
}

#else
// K0: size in pixels, the metal's row; K1: melt, ghost, dpi, 0; K2: which way, which order, lumpiness, gather; K3: phase, ripple, flash, white
// K4: sweep middle, sweep width, time, seed; K5: ink left, ink width, turned round, ring; K6: the ink's middle
float angle(float2 v)
{
    float2 a = abs(v); float t = min(a.x, a.y) / max(max(a.x, a.y), 1e-5), q = t * t;
    float r = t * (0.99997726 + q * (-0.33262347 + q * (0.19354346 + q * (-0.11643287 + q * (0.05265332 - q * 0.01172120)))));
    if (a.y > a.x) r = 1.57079633 - r;
    if (v.x < 0.0) r = 3.14159265 - r;
    return v.y < 0.0 ? -r : r;
}
float rnd(float2 c, float s) { return frac(sin(dot(c, float2(127.1, 311.7)) + s * 17.31) * 43758.5453); }
float grid(float2 q, float s) { float2 i = floor(q), f = q - i; f = f * f * (3.0 - 2.0 * f); return lerp(lerp(rnd(i, s), rnd(i + float2(1, 0), s), f.x), lerp(rnd(i + float2(0, 1), s), rnd(i + 1, s), f.x), f.y); }
float speckle(float2 q, float a, float b, float s) { return saturate((grid(q / a, s) * 0.7 + grid(q / b, s + 3.0) * 0.3 - 0.08) / 0.84); }
float order(float2 q)
{
    float d = K1.z, w = K2.y;
    if (w > 2.5 && w < 3.5) return speckle(q, 12 * d, 6 * d, K4.w + 9.0);
    float nz = speckle(q, 46 * d, 17 * d, K4.w);
    if (w < 0.5) return nz;
    if (w > 3.5) return 0.9 * rnd(floor(q / (36.0 * d)), K4.w + 5.0) + 0.1 * nz;
    float x = saturate((q.x - K5.x) / K5.y);
    if (w > 1.5) return 0.88 * x + 0.12 * nz;
    if (K5.w > 0.5) x = (angle(q - K6.xy) + 3.14159265) / 6.2831853;
    if (K5.z > 0.5) x = 1.0 - x;
    return 0.82 * x + 0.18 * nz;
}
float along(float2 q) { return K1.x <= 0.0 ? -1.0 : (1.55 * K1.x - 0.9 * order(q)) / 0.5; }
float4 look(float2 q)
{
    float2 uv = q / K0.xy;
    if (any(uv < 0.0) || any(uv > 1.0)) return 0;
    float4 m = tex2Dlod(B, float4(uv, 0, 0)); float ink = tex2Dlod(A, float4(uv, 0, 0)).a;
    if (ink + m.w < 0.01) return 0;
    float p = along(q), ml = p <= 0.0 ? 0.0 : sm(p / 0.6) * K2.z, keep = p <= 0.55 ? 1.0 : 1.0 - sm((p - 0.55) / 0.45);
    float a = lerp(ink, m.w, ml) * keep * K1.y;
    float u = lerp(m.x, m.y, ml) + K3.x + (speckle(q, 21 * K1.z, 9 * K1.z, K4.w + 6.0) - 0.5) * 230.0 * K3.y;
    float3 c = lerp(tex2Dlod(L, float4(frac(u), K0.z, 0, 0)).rgb, 1.0, K3.w);
    if (K2.x == 6.0 && p > -0.6 && p < 1.2) { float b = (p - 0.2) / 0.22; c = lerp(c, 1.0, exp(-b * b) * 0.85); }
    float g = (q.x - K4.x) / K4.y;
    float f = (155.0 + 100.0 * saturate(m.z * 2.2)) / 255.0 * (1.0 + 0.30 * exp(-min(g * g, 40.0))) * K3.z;
    return float4(min(c * f, 1.0) * a, a);
}
float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    float2 o = uv * K0.xy, c = K6.xy, q = (o - K0.xy * 0.5) / K2.w + K0.xy * 0.5;
    float k = K2.x, d = K1.x, dp = K1.z, t = K4.z, w = K0.x, h = K0.y;
    if (d <= 0.0) return look(q);
    if (k == 2.0 || k == 4.0)
    {
        // pressed flat, or pulled together: the strongest of a few spots that end up here
        float z = 1.0 - 0.93 * sm(d / (k == 2.0 ? 0.55 : 0.65)); float4 best = 0;
        [loop] for (int i = 0; i < 4; i++) { float2 r = q + (i - 1.5) * 0.25 * (k == 2.0 ? float2(0, 1) : float2(0.7, 0.7)); float2 s = k == 2.0 ? float2(r.x, c.y + (r.y - c.y) / z) : c + (r - c) / z; float4 v = look(s); if (v.a > best.a) best = v; }
        return best;
    }
    if (k == 9.0) { float v = sm(d / 0.9); float2 r = (q - c) / (1.0 - 0.85 * v * v); float g = -v * 7.0 * (0.4 + 0.6 * (1.0 - min(1.0, length(r) / (w * 0.5)))); float sn = sin(g), cs = cos(g); return look(c + float2(r.x * cs - r.y * sn, r.x * sn + r.y * cs)); }
    if (k == 12.0) { float v = sm(d / 0.8); return look(c + (q - c) / (1.0 + 1.6 * v * v)); }
    if (k == 13.0) { float v = sm(d / 0.8); float s = frac(floor(q.y / max(1.0, 5.0 * dp)) * 0.5) < 0.25 ? 1.0 : -1.0; return look(q - float2(s * v * v * w * 0.6, 0)); }
    if (k == 8.0 || k == 10.0 || k == 11.0 || k == 14.0)
    {
        // how far a spot has moved depends on where it came from: found in a few rounds
        float2 s = q; float v = sm(d / 0.7);
        [loop] for (int i = 0; i < 6; i++)
        {
            float p = clamp(along(s), 0.0, 1.2); float2 m;
            if (k == 8.0) m = float2(6.0 * sin(s.y * 0.05 + t * 5.0), 16.0 * sin(s.x * 0.045 + t * 6.0)) * dp * v;
            else if (k == 10.0) m = float2(3.0 * dp * p * sin(s.y * 0.1 + s.x), p * p * h * 0.55);
            else if (k == 11.0) m = float2(10.0 * dp * p * sin(s.y * 0.06 + t * 2.0 + s.x * 0.02), -p * p * h * 0.5);
            else m = float2(2.0 * dp * sin(t * 4.0 + s.x * 0.1) * p, p * p * p * h * 0.9 + p * 14.0 * dp);
            s = lerp(s, q - m, 0.7);
        }
        return look(s);
    }
    return look(q);
}
#endif
