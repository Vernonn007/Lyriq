sampler2D Input : register(s0);
float4 C0 : register(c0);   // resX, resY, zoom, time
float4 C1 : register(c1);   // yShift, tiltX, waveSpeed, waveHeight
float4 C2 : register(c2);   // w1f w1a w2f w2a
float4 C3 : register(c3);   // w3fx w3fz w3a split
float4 C4 : register(c4);   // fold stepBase patSoft glowI
float4 C5 : register(c5);   // glowSp curveForm curveAmp shading
float4 C6 : register(c6);   // palFreq chroma palShift satX
float4 C7 : register(c7);   // balX balY edgeFade area
float4 C8 : register(c8);   // isPath pathCount maskCount overlay
float4 C9 : register(c9);   // palette phase
float4 C10 : register(c10); // palette base
float4 C11 : register(c11); // palette amp
float4 C12 : register(c12); // palette amp2
float4 C13 : register(c13); // bg rgb, overlay gain
float4 C14 : register(c14); // grainAmount grainDistribution grainScale grainSoftness
float4 C15 : register(c15); // grainDistortion grainDrift
float4 C16 : register(c16); // viewOffX viewOffY elemW elemH
float4 Path[24] : register(c17);
float4 Mask[24] : register(c41);

float sm(float a, float b, float x) { float t = saturate((x - a) / (b - a)); return t * t * (3.0 - 2.0 * t); }

float curveProfile(float form, float x)
{
    if (form < 0.5) return 0.0;
    if (form < 1.5) return x * x;
    if (form < 2.5) return -(x * x);
    if (form < 3.5) return x * (x * x - 1.1);
    if (form < 4.5) return sin(x * 1.7);
    float c = exp(1.15 * x);
    return 0.5 * (c + 1.0 / c) - 1.0;
}
float curveSlope(float form, float x)
{
    if (form < 0.5) return 0.0;
    if (form < 1.5) return 2.0 * x;
    if (form < 2.5) return -2.0 * x;
    if (form < 3.5) return 3.0 * x * x - 1.1;
    if (form < 4.5) return 1.7 * cos(x * 1.7);
    float c = exp(1.15 * x);
    return 0.575 * (c - 1.0 / c);
}

float2 pathPoint(int i, float2 res, float minRes)
{
    float4 q = Path[i / 2];
    float2 p = (i % 2 == 0) ? q.xy : q.zw;
    return float2((p.x * 2.0 - 1.0) * (res.x / minRes), -(p.y * 2.0 - 1.0) * (res.y / minRes));
}

float2 pathUv(float2 pp, float2 res)
{
    float minRes = min(res.x, res.y);
    float2 a = pathPoint(0, res, minRes);
    float m = 1e9, run = 0.0, wsum = 0.0, asum = 0.0, xsum = 0.0;
    int pc = (int)C8.y;
    [unroll] for (int i = 1; i < 48; i++)
    {
        if (i < pc)
        {
            float2 b = pathPoint(i, res, minRes);
            float2 ba = b - a, pa = pp - a;
            float len = max(sqrt(dot(ba, ba)), 1e-5);
            float hh = saturate(dot(pa, ba) / (len * len));
            float2 d2 = pa - ba * hh;
            float d = sqrt(dot(d2, d2));
            if (d < m) { float k = exp((d - m) * 8.0); wsum *= k; asum *= k; xsum *= k; m = d; }
            float wgt = exp((m - d) * 8.0);
            wsum += wgt; asum += wgt * (run + hh * len); xsum += wgt * (ba.x * pa.y - ba.y * pa.x) / len;
            run += len; a = b;
        }
    }
    wsum = max(wsum, 1e-6);
    float along = asum / wsum - 0.5 * run;
    return float2(sqrt(along * along + 0.36), xsum / wsum);
}

void march(float2 v, float time, out float3 col, out float sheetW)
{
    float inv = rsqrt(dot(v, v) + 1.0);
    float3 rd = float3(v * inv, inv);
    float total = 0.0, sw = 0.0;
    float3 acc = float3(0, 0, 0);
    float wTime = time * C1.z;
    float stepScale = 38.0 / STEPS;
    float W1F = C2.x, W1A = C2.y, W2F = C2.z, W2A = C2.w, W3FX = C3.x, W3FZ = C3.y, W3A = C3.z, split = C3.w;
    float fold = C4.x, stepBase = C4.y, patSoft = C4.z, glowI = C4.w;
    [loop] for (int si = 0; si < STEPS; si++)
    {
        float cx = rd.x * total, cy = rd.y * total, cz = rd.z * total - 2.0;
        float wave = (sin(cx * W1F + wTime) * W1A + sin(cz * W2F - wTime * 0.6) * W2A + sin(cx * W3FX - cz * W3FZ + wTime * 1.6) * W3A) * C1.w;
        if (C5.z != 0.0) wave += C5.z * 7.0 * curveProfile(C5.y, cx / 7.0);
        float dW = abs(cy - wave), dR = abs(cy - (wave - split)), dB = abs(cy - (wave + split));
        if (total > 0.7) { float sb = 0.15 / (dW * dW + 0.01); sw += sb * sb; }
        float fx = cx / fold, fy = cy / fold, fz = cz / fold;
        float stepSize = (min(dW - 0.08, 0.0) + stepBase) * stepScale;
        total += stepSize;
        if (total >= 36.5) break;
        float pX = sin(fx + cos(fy) * cos(fz));
        float pY = sin(fz + sin(fy) * cos(fx + time));
        float basePat = sm(0.5 - 0.34 * patSoft, 0.7 + 0.22 * patSoft, pX * pY);
        basePat = basePat + (0.78 - basePat) * (patSoft * 0.7);
        float blend = 0.15 / (dW * dW + 0.01);
        float mixed = basePat + (1.0 - basePat) * blend;
        float mR = basePat + (1.0 - basePat) * (0.15 / (dR * dR + 0.01));
        float mB = basePat + (1.0 - basePat) * (0.15 / (dB * dB + 0.01));
        float glow = glowI / (C5.x + stepSize);
        float fade = sm(36.5, 7.3, total);
        float arg = total * C6.x;
        float3 pal = max(float3(0, 0, 0), C10.xyz + C11.xyz * cos(arg + C9.xyz + C6.z) + C12.xyz * cos(2.0 * (arg + C6.z)));
        float mean = (pal.x + pal.y + pal.z) / 3.0;
        pal = mean + (pal - mean) * C6.y;
        float shadeMix = C5.w * saturate(blend);
        if (shadeMix > 0.0)
        {
            float wx = fx * fold, wz = fz * fold;
            float dWdx = (cos(wx * W1F + wTime) * W1F * W1A + cos(wx * W3FX - wz * W3FZ + wTime * 1.6) * W3FX * W3A) * C1.w + C5.z * curveSlope(C5.y, wx / 7.0);
            float dWdz = (cos(wz * W2F - wTime * 0.6) * W2F * W2A - cos(wx * W3FX - wz * W3FZ + wTime * 1.6) * W3FZ * W3A) * C1.w;
            float3 n = float3(-dWdx, 1.0, -dWdz);
            float3 l = float3(-0.4, 0.85, -0.3);
            float lit = 0.5 + 0.5 * (dot(n, l) / (length(n) * length(l)));
            float shade = 1.0 + (0.28 + 1.25 * lit - 1.0) * shadeMix;
            pal *= shade;
        }
        float k = glow * fade * stepScale;
        acc += k * float3(mR, mixed, mB) * pal;
    }
    col = acc; sheetW = sw;
}

float fineNoise(float2 p)
{
    float3 p3 = frac(float3(p.xyx) * 8.6231);
    p3 += dot(p3, p3.yzx + 67.92);
    return frac((p3.x + p3.y) * p3.z);
}

float areaMaskOf(float area, float3 lc)
{
    float peak = max(lc.x, max(lc.y, lc.z)), trough = min(lc.x, min(lc.y, lc.z));
    float chroma = max(peak - trough, 0.0);
    float whole = sm(0.015, 0.12, peak), core = sm(0.14, 0.65, peak);
    float glow = sm(0.045, 0.20, peak) * (1.0 - sm(0.50, 0.90, peak));
    float bands = whole * sm(0.035, 0.24, chroma), veil = sm(0.008, 0.075, peak) * (1.0 - sm(0.18, 0.48, peak));
    if (area < 0.5) return whole;
    if (area < 1.5) return core;
    if (area < 2.5) return glow;
    if (area < 3.5) return bands;
    return veil;
}

#if GRAIN > 0
float3 permute3(float3 x) { float3 y = (x * 34.0 + 1.0) * x; return y - 289.0 * floor(y / 289.0); }
float snoise(float2 v)
{
    const float4 Cc = float4(0.211324865405187, 0.366025403784439, -0.577350269189626, 0.024390243902439);
    float2 i = floor(v + dot(v, Cc.yy));
    float2 x0 = v - i + dot(i, Cc.xx);
    float2 i1 = (x0.x > x0.y) ? float2(1.0, 0.0) : float2(0.0, 1.0);
    float4 x12 = x0.xyxy + Cc.xxzz;
    x12.xy -= i1;
    i = i - 289.0 * floor(i / 289.0);
    float3 p = permute3(permute3(i.y + float3(0.0, i1.y, 1.0)) + i.x + float3(0.0, i1.x, 1.0));
    float3 m = max(0.5 - float3(dot(x0, x0), dot(x12.xy, x12.xy), dot(x12.zw, x12.zw)), 0.0);
    m = m * m; m = m * m;
    float3 x = 2.0 * frac(p * Cc.www) - 1.0;
    float3 h = abs(x) - 0.5;
    float3 ox = floor(x + 0.5);
    float3 a0 = x - ox;
    m *= 1.79284291400159 - 0.85373472095314 * (a0 * a0 + h * h);
    float3 g;
    g.x = a0.x * x0.x + h.x * x0.y;
    g.yz = a0.yz * x12.xz + h.yz * x12.yw;
    return 130.0 * dot(m, g);
}
float2 rot2(float2 uv, float th) { float c = cos(th), s = sin(th); return float2(c * uv.x - s * uv.y, s * uv.x + c * uv.y); }
float hash21(float2 p) { float3 p3 = frac(float3(p.xyx) * 0.1031); p3 += dot(p3, p3.yzx + 33.33); return frac((p3.x + p3.y) * p3.z); }
float valueNoise(float2 st)
{
    float2 i = floor(st), f = frac(st);
    float a = hash21(i), b = hash21(i + float2(1, 0)), c = hash21(i + float2(0, 1)), d = hash21(i + float2(1, 1));
    float2 u = f * f * (3.0 - 2.0 * f);
    return lerp(lerp(a, b, u.x), lerp(c, d, u.x), u.y);
}
float4 fbm(float2 n0, float2 n1, float2 n2, float2 n3)
{
    float amp = 0.2; float4 t = float4(0, 0, 0, 0);
    [unroll] for (int k = 0; k < 3; k++)
    {
        n0 = rot2(n0, 0.3); n1 = rot2(n1, 0.3); n2 = rot2(n2, 0.3); n3 = rot2(n3, 0.3);
        t.x += valueNoise(n0) * amp; t.y += valueNoise(n1) * amp; t.z += valueNoise(n2) * amp; t.z += valueNoise(n3) * amp;
        n0 *= 1.99; n1 *= 1.99; n2 *= 1.99; n3 *= 1.99; amp *= 0.6;
    }
    return t;
}
float3 grainShape(float2 g, float intensity, float amount, float softness)
{
    float baseNoise = snoise(g * 0.5);
    float4 f = fbm(0.002 * g + 10.0, 0.003 * g, 0.001 * g, rot2(0.4 * g, 2.0));
    float grainDist = baseNoise * snoise(g * 0.2) - f.x - f.y;
    float rawNoise = 0.75 * baseNoise - f.w - f.z;
    float noise = clamp(rawNoise, 0.0, 1.0);
    float shape = 0.0;
    shape += intensity * 2.0 / 4.0 * (grainDist + 0.5);
    shape += amount * 10.0 / 4.0 * noise;
    float aa = 0.02;
    shape = clamp(shape - 0.5 / 4.0, 0.0, 1.0);
    float total = sm(0.0, softness + 2.0 * aa, clamp(shape * 4.0, 0.0, 1.0));
    return float3(total, shape * 3.0, aa);
}
float3 specStop(float angle)
{
    float3 c = saturate(0.5 * (C10.xyz + C11.xyz * cos(angle + C9.xyz) + C12.xyz * cos(2.0 * angle)));
    float l = dot(c, float3(0.2125, 0.7154, 0.0721));
    return lerp(float3(l, l, l), c, C6.y);
}
float trans(float mixer, float idx, float soft, float aa)
{
    float t = clamp(mixer - idx, 0.0, 1.0);
    return sm(0.5 - 0.5 * soft - aa, 0.5 + 0.5 * soft + aa, t);
}
float3 specGrad(float mixer, float soft, float aa)
{
    const float q = 1.5707963267948966;
    float b = C6.z + 2.0 * q;
    float3 g = specStop(b);
    g = lerp(g, specStop(b + q), trans(mixer, 0.0, soft, aa));
    g = lerp(g, specStop(b + 2.0 * q), trans(mixer, 1.0, soft, aa));
    g = lerp(g, specStop(b + 3.0 * q), trans(mixer, 2.0, soft, aa));
    return g;
}
#endif

float4 main(float2 uvTex : TEXCOORD0) : COLOR0
{
    float2 res = C0.xy;
    float2 fragCoord = float2(C16.x + uvTex.x * C16.z, res.y - (C16.y + uvTex.y * C16.w));
    float minRes = min(res.x, res.y);
    float time = C0.w;
    float2 uv;
    [branch] if (C8.x > 0.5)
    {
        uv = pathUv((2.0 * fragCoord - res) / minRes, res) * C0.z;
    }
    else
    {
        uv = (2.0 * fragCoord - res) / res.y * C0.z;
        uv.y += C1.x;
        uv.y += C1.y * uv.x;
    }
    float3 light; float sheetW;
    march(uv, time, light, sheetW);
    {   // roll the brightest light off gently so big white areas don't blow out
        float pk = max(light.x, max(light.y, light.z));
        if (pk > 0.5) { float over = pk - 0.5; light *= (0.5 + over / (1.0 + over * 3.0)) / pk; }
    }

#if GRAIN > 0
    float grainAmount = min(1.0, C14.x);
    float areaMask = areaMaskOf(C7.w, light);
    [branch] if (grainAmount > 0.0 && areaMask > 0.0)
    {
        float driftPhase = time * 0.1;
        float2 drift = float2(cos(driftPhase), sin(driftPhase)) * (96.0 * C15.y);
        float refScale = 720.0 / max(minRes, 1.0);
        float2 gUv = fragCoord * refScale * C14.z + drift;
        float surfaceHit = 1.0 - exp(-0.035 * max(sheetW, 0.0));
        float surfaceDist = pow(saturate(surfaceHit), 0.75);
        float distMask = lerp(1.0, surfaceDist, C14.y);
        float amountGate = sm(0.0, 0.05, grainAmount);
        float3 gs = grainShape(gUv, C15.x * amountGate, grainAmount, C14.w);
        float3 gcol = specGrad(gs.y, C14.w, gs.z);
        float op = saturate(gs.x * areaMask * distMask * 1.55);
        float3 paperOver = lerp(light, gcol, op);
        float3 emission = gcol * op;
        float3 lum = light + (float3(1, 1, 1) - saturate(light)) * emission;
        light = lerp(paperOver, lum, C14.y);
    }
#endif

    float coverage = 1.0;
    int mc = (int)C8.z;
    float sx = fragCoord.x / res.x, sy = fragCoord.y / res.y;
    [unroll] for (int mi = 0; mi < 12; mi++)
    {
        if (mi < mc)
        {
            float4 a = Mask[mi * 2], b = Mask[mi * 2 + 1];
            float cxm = (a.x + 1.0) / 2.0, cym = (1.0 - a.y) / 2.0;
            float shortEdge = max(minRes, 1.0);
            float dx = (sx - cxm) * (res.x / shortEdge), dy = (sy - cym) * (res.y / shortEdge);
            float r = b.x * 3.14159265 / 180.0, cr = cos(r), sr = sin(r);
            float lx = (dx * cr + dy * sr) * (200.0 / a.z), ly = (-dx * sr + dy * cr) * (200.0 / a.w);
            float dist = sqrt(lx * lx + ly * ly);
            float feather = saturate(b.y / 100.0);
            float cov = (feather <= 1e-5) ? ((dist >= 1.000001) ? 0.0 : 1.0) : 1.0 - sm(1.0 - feather, 1.0 + feather, dist);
            coverage *= 1.0 - cov;
        }
    }
    if (mc > 0) light *= (1.0 - coverage);
    float lm = dot(light, float3(0.2125, 0.7154, 0.0721));
    light = lm + (light - lm) * C6.w;
    float3 stops = float3(0.45 * C7.x + 0.25 * C7.y, -0.25 * C7.x + 0.25 * C7.y, -0.25 * C7.x - 0.45 * C7.y);
    light *= exp2(stops);
    if (C7.z > 0.0)
    {
        float2 scr = float2(sx, sy);
        float2 edge = min(scr, 1.0 - scr);
        light *= sm(0.0, C7.z, edge.x) * sm(0.0, C7.z, edge.y);
    }
    float dither = (fineNoise(fragCoord + float2(12.34, 56.78)) - 0.5) / 128.0;
    light += dither;
    float l = saturate(max(light.x, max(light.y, light.z)));
    float keyed = lerp(l, l * l * (3.0 - 2.0 * l), 0.5);
    float bgLum = dot(C13.xyz, float3(0.2125, 0.7154, 0.0721));
    float gain = keyed + (1.0 - keyed) * bgLum;
    float3 rgb = saturate(light * gain + C13.xyz * (1.0 - keyed));
    if (C8.w > 0.5) return float4(rgb * keyed, keyed) * C13.w;
    return float4(rgb, 1.0);
}
