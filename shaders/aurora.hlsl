// Aurora: curtains of northern lights in the cover's colours ripple across a night sky full of stars, above a dark mountain
// ridge and a still lake that mirrors them. The light brightens and folds with the beat.

float ridged(float x)
{
    float a = 1.0 - abs(vnoise(float2(x, 3.1)) * 2.0 - 1.0);
    float b = 1.0 - abs(vnoise(float2(x * 2.3, 7.7)) * 2.0 - 1.0);
    float c = vnoise(float2(x * 7.0, 1.3));
    return a * a * 0.6 + b * b * 0.3 + c * 0.1;
}

float fbm2(float2 p)
{
    return vnoise(p) * 0.62 + vnoise(p * 2.13 + 17.3) * 0.38;
}

float3 sky(float3 rd, float t, float energy, float beat)
{
    // night sky: deep blue at the top, a little lighter near the horizon
    float h = saturate(rd.y);
    float3 col = lerp(float3(0.035, 0.05, 0.09), float3(0.008, 0.012, 0.03), pow(h, 0.6));
    // stars
    float2 sp = rd.xz / (rd.y + 0.25) * 90.0;
    float2 cell = floor(sp);
    float3 sh = hash32(cell);
    float2 sf = frac(sp) - (sh.xy * 0.8 + 0.1);
    float star = smoothstep(0.06, 0.0, length(sf)) * step(0.82, sh.z) * (0.55 + 0.45 * sin(t * (1.0 + sh.x * 3.0) + sh.y * 30.0));
    col += star * 0.9 * smoothstep(0.02, 0.2, h);
    // the aurora: light gathered through a stack of curtains above us
    float3 acc = float3(0, 0, 0);
    float gain = 0.8 + 0.7 * energy + 0.5 * beat;
    [loop] for (int i = 0; i < 30; i++)
    {
        float fi = float(i);
        float layer = 0.8 + fi * 0.035;                 // height of this slice of curtain
        float2 p = rd.xz / max(rd.y, 0.03) * layer;      // where the ray meets it
        float2 q = p * float2(0.55, 0.9) + float2(t * 0.025, -t * 0.012);
        float fold = sin(q.x * 1.7 + fbm2(q * 0.7) * 3.2 + t * 0.15);
        float band = exp(-abs(q.y - 1.75 - fold * 0.55) * 2.6)                // the main wavy ribbon
                   + 0.6 * exp(-abs(q.y - 3.2 - fold * 0.9 + sin(q.x * 0.6 + t * 0.07)) * 2.0);   // a fainter one further off
        float rn = vnoise(float2(q.x * 11.0 + fold * 2.0, fi * 0.12 + t * 0.35));
        float rays = 0.25 + 0.95 * rn * rn;                // the fine vertical rays
        float k = band * rays * exp(-fi * 0.075);
        float3 c = lerp(C2.rgb, C3.rgb, saturate(fi / 22.0));
        c = lerp(c, C4.rgb, smoothstep(18.0, 30.0, fi) * 0.6);
        acc += c * k;
    }
    col += acc * 0.095 * gain * smoothstep(0.0, 0.1, rd.y);
    return col;
}

float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    float t = C0.z, energy = saturate(C2.w), beat = saturate(C1.w);
    float aspect = C0.w;
    float horizon = 0.70;                                   // the lake shore, from the top of the screen
    float x = (uv.x - 0.5) * aspect;
    // the mountain ridge
    float ridge = horizon - 0.03 - 0.3 * ridged(x * 1.1 + 2.0);
    float px = 1.5 / C0.y;                                  // one and a half pixels: the soft edge of the ridges
    float3 col = float3(0, 0, 0);
    if (uv.y < horizon)
    {
        // the mountains: almost black, lit faintly by the aurora along their top edge, with a mist at their feet
        float rim = exp(-max(uv.y - ridge, 0.0) * 120.0);
        float3 glow = lerp(C2.rgb, C3.rgb, 0.5) * 0.12;
        float3 mtn = float3(0.012, 0.016, 0.025) + glow * rim + float3(0.02, 0.03, 0.05) * smoothstep(ridge, horizon, uv.y) * 0.6;
        float m = smoothstep(ridge - px, ridge + px, uv.y);
        float3 skyc = float3(0, 0, 0);
        if (m < 1.0) skyc = sky(normalize(float3(x, (horizon - uv.y) * 1.25 + 0.02, 1.0)), t, energy, beat);
        col = lerp(skyc, mtn, m);
    }
    else
    {
        // the lake: the sky and the mountains mirrored, darker, with slow, gentle ripples
        float d = uv.y - horizon;
        float ripx = (vnoise(float2(x * 9.0, d * 90.0 - t * 0.5)) - 0.5) * 0.006 * (0.3 + d * 3.0);
        float my = horizon - d * 1.1;
        float mx = x + ripx;
        float mridge = horizon - 0.03 - 0.3 * ridged(mx * 1.1 + 2.0);
        float m = smoothstep(mridge - px * 1.1, mridge + px * 1.1, my);
        float3 skyc = float3(0, 0, 0);
        if (m < 1.0) skyc = sky(normalize(float3(mx, (horizon - my) * 1.25 + 0.02, 1.0)), t, energy, beat) * 0.55;
        col = lerp(skyc, float3(0.01, 0.013, 0.02), m) * (1.0 - smoothstep(0.0, 0.25, d) * 0.4);
    }
    if (uv.y > horizon)
    {
        // the lyrics mirrored in the lake, live: rippling, softened and darker the further down they go
        float d = uv.y - horizon;
        float wob = (vnoise(float2(uv.x * 4.0, d * 60.0 - t * 0.8)) - 0.5) * 0.0028 * (0.3 + d * 3.0);   // calm water: the words stay readable
        float2 m = float2(uv.x + wob, horizon - d);
        float4 lyr = float4(0, 0, 0, 0);
        [loop] for (int k = 0; k < 5; k++)
        {
            float o = (float(k) - 2.0) * (0.0005 + d * 0.0025);
            lyr += tex2Dlod(Input, float4(float2(m.x, m.y + o), 0, 0));
        }
        lyr /= 5.0;
        float k2 = 0.55 * (1.0 - smoothstep(0.0, 0.3, d)) + 0.15;
        // where words have sunk into the water right here, they hide the reflection (no double image)
        float under = tex2Dlod(Input, float4(uv, 0, 0)).a;
        k2 *= 1.0 - saturate(under * 1.6);
        col = col * (1.0 - lyr.a * k2) + lyr.rgb * k2 * 0.85;
    }
    float2 v = uv - 0.5;
    col *= 1.0 - dot(v, v) * 0.7;
    col += (hash12(uv * C0.xy + t) - 0.5) / 255.0;          // no banding in the dark gradients
    return float4(saturate(col), 1.0);
}

