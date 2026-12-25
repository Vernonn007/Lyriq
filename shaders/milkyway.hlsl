// Milky Way: a photographic night sky (Input: rendered once at 4096x2304 — the band of the galaxy across the screen, its star
// clouds and dark dust lanes, ~160,000 stars). The sky drifts very slowly; the band's glow breathes with the bass and swells on
// the beat; the stars twinkle with the highs; now and then a strong beat sends a shooting star across.
float4 R6 : register(c6);   // x: shooting star progress (0..1, <0 none), y: its seed, z: its brightness
float4 R7 : register(c7);   // x: bass (smoothed), y: beat flash, z: highs (smoothed)
float4 R8 : register(c8);   // with Constellation lyrics: the star just lit (x, y in the window), how strongly, and its wave's radius
// (the sky's slow wheeling and drift are done by Lyriq on the picture itself, at its full resolution, so it stays sharp)

float4 R9 : register(c9);   // how the sky has wheeled and drifted: angle, x, y; w: how much of it the window sees
float4 R10 : register(c10); // the sky picture's size over the window's
float3 sky(float2 p)
{
    float2 q = 0.5 + (p - 0.5) * R9.w + R9.yz - float2(0.5, 1.35);
    q.x *= C0.w;
    float c = cos(R9.x), s = sin(R9.x);
    q = float2(c * q.x - s * q.y, s * q.x + c * q.y);
    q.x /= C0.w;
    q += float2(0.5, 1.35);
    return tex2Dlod(Input, float4(0.5 + (q - 0.5) / R10.xy, 0, 0)).rgb;
}

float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    float t = C0.z;
    float2 p = uv;
    float3 c = sky(p);
    // the glow (the sky blurred) and the stars (what stands out of it), so each can follow the music on its own
    float2 px = 1.0 / C0.xy;
    float3 g = (sky(p + float2(9.0, 0.0) * px) + sky(p - float2(9.0, 0.0) * px) + sky(p + float2(0.0, 9.0) * px)
              + sky(p - float2(0.0, 9.0) * px) + sky(p + float2(6.0, 6.0) * px) + sky(p - float2(6.0, 6.0) * px)) / 6.0;
    float3 stars = max(c - g, 0.0);
    float3 glow = c - stars;
    // the glow breathes with the bass and swells on the beat (most where the band is brightest)
    float band = smoothstep(0.03, 0.25, lum(g));
    glow *= 0.92 + (0.45 * R7.x + 0.3 * R7.y) * (0.35 + 0.65 * band);
    // each star twinkles on its own; the highs make them sparkle
    float h = hash12(floor(p * C0.xy / 48.0));
    float tw = 1.0 + (0.18 + 0.5 * R7.z) * sin(t * (2.0 + 5.0 * h) + h * 50.0);
    // with Constellation lyrics: the star just lit sends a wave through the sky round it; the real stars it passes flare
    float2 A2 = float2(C0.w, 1.0);
    float ld = length((uv - R8.xy) * A2);
    float ring = exp(-pow((ld - R8.w) / 0.035, 2.0));
    float near = exp(-ld * ld / 0.018);
    float lk = R8.z;
    glow *= 1.0 + lk * 0.35 * near;
    float3 col = glow + stars * tw * (1.05 + 0.25 * R7.y) * (1.0 + lk * (3.0 * ring + 1.4 * near));

    // a shooting star: a thin bright streak with a fading tail, crossing a part of the sky in under a second
    if (R6.x >= 0.0)
    {
        float s = R6.y;
        float2 a0 = float2(0.15 + 0.6 * frac(s * 7.13), 0.08 + 0.3 * frac(s * 3.71));
        float2 dir = normalize(float2(0.8 + 0.4 * frac(s * 5.3), 0.35 + 0.3 * frac(s * 9.1)));
        float2 asp = float2(C0.w, 1.0);
        float len = 0.35;
        float2 head = a0 + dir * len * R6.x;
        float2 q = (uv - head) * asp;
        float2 dd = normalize(dir * asp);
        float along = -dot(q, dd);                                       // distance back along the tail
        float across = abs(q.x * dd.y - q.y * dd.x);
        float tail = 0.12 * (0.4 + 0.6 * R6.x);
        float streak = smoothstep(0.0018, 0.0, across) * step(0.0, along) * saturate(1.0 - along / tail) * step(along, tail);
        float headGlow = exp(-dot(q, q) / 0.00004);
        float fade = sin(saturate(R6.x) * 3.14159);
        col += float3(0.85, 0.92, 1.0) * (streak * 1.4 + headGlow * 1.2) * fade * R6.z;
    }

    float2 v = uv - 0.5;
    col *= 1.0 - dot(v, v) * 0.4;
    col += (hash12(uv * C0.xy + frac(t) * 91.0) - 0.5) * 0.01;
    return float4(saturate(col), 1.0);
}
