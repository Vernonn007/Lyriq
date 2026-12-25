// Rain on glass, simulated. RainSim (on the CPU) keeps every drop on the window: where it landed, how big it has grown, how
// it slides and merges and the trail of droplets it leaves, and draws them all into a water map (Water, s2): for each point
// of the glass, how thick the water is (b) and where the light passing through it comes from (rg, an offset in map pixels;
// a drop is a little lens, so it shows the scene behind it flipped). This shader only looks through that glass: the cover
// deep out of focus behind it (Input, blurred once per song), and inside each drop the sharp cover (Aux), refracted, with
// the dark edge where the drop curves away, a glint of light on its upper side and a soft caustic glow along its bottom.
float4 R7 : register(c7);   // the water map's size in pixels
float4 R8 : register(c8);   // how strongly the lyrics light up the water
sampler2D Aux : register(s1);
sampler2D Water : register(s2);
sampler2D Near : register(s3);   // the lyrics, a little soft
sampler2D Far : register(s4);    // their light, spread far around them
float3 far(float2 uv) { return tex2Dlod(Far, float4(uv, 0, 0)).rgb; }

// the cover fits the window's height; beyond its sides it continues as its own reflection, which this far out of focus
// simply reads as more of the same scene
float2 fitUv(float2 uv)
{
    float2 p = float2((uv.x - 0.5) * C0.w, uv.y - 0.5) / 1.15 + 0.5;
    p = abs(p); p = 1.0 - abs(1.0 - p);
    // the outermost 3% of the cover is never shown: many covers have a thin dark border there, and where the picture is
    // mirrored to fill a wide window that border became a straight line down the whole screen
    return 0.03 + 0.94 * p;
}

float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    float4 m = tex2Dlod(Water, float4(uv, 0, 0));
    float th = m.b * (255.0 / 160.0);                          // water thickness
    float2 o = (m.rg * 255.0 - 128.0) * 0.5;                   // where its light comes from, in map pixels
    float2 ouv = o / max(R7.xy, 1.0);
    float a = smoothstep(0.26, 0.36, th);                      // the drop's edge, smooth over about a pixel

    float3 bg = tex2Dlod(Input, float4(fitUv(uv), 0, 0)).rgb * 0.88;
    // a damp streak where a drop has run: the glass there is a touch clearer
    float wet = smoothstep(0.04, 0.2, th) * (1.0 - a);
    bg = lerp(bg, tex2Dlod(Aux, float4(fitUv(uv), 0, 0)).rgb * 0.9, 0.1 * wet);       // (just a touch clearer, never a dark line)
    // inside a drop: the scene behind it, flipped and pulled partly into focus (as a camera focused on the glass sees it)
    float3 rs = tex2Dlod(Aux, float4(fitUv(uv + ouv), 0, 0)).rgb;
    float3 rb = tex2Dlod(Input, float4(fitUv(uv + ouv), 0, 0)).rgb;
    float3 refr = lerp(rb, rs, 0.72);
    refr = saturate((refr - lum(refr)) * 1.25 + (lum(refr) - 0.5) * 1.2 + 0.5) * 0.86;   // a lens gathers the scene: crisper, richer
    float3 col = lerp(bg, refr, a);

    // where in its drop this point is: its direction from the centre, and how far out (from the water's dome profile)
    float2 n = -o / (length(o) + 1e-3);
    float q = saturate(1.0 - sqrt(saturate(th / 1.6)));                 // 0 at the centre, 1 at the rim
    float2 lp = n * sqrt(q);
    float rim = a * smoothstep(0.42, 0.95, q);
    col *= 1.0 - rim * 0.72;                                   // the dark edge where it curves away (light bends out of it)
    // a small soft window-light reflection near its top, and a fainter one at the bottom (light passing through)
    // a small sharp glint of the window's light near its top, and light gathered at the bottom where it focuses through
    float hi = smoothstep(0.17, 0.04, length(lp - float2(-0.3, -0.4))) * a;
    float lo2 = smoothstep(0.38, 0.08, length((lp - float2(0.08, 0.58)) * float2(0.8, 1.8))) * a;
    col += hi * (0.5 + 0.4 * lum(bg)) + refr * lo2 * 0.35;
    float2 v = uv - 0.5;
    col *= 1.0 - dot(v, v) * 0.5;

    // the lyrics' own light: it hangs faintly on the damp glass, each drop holds a small bent picture of the words, and on the side
    // away from them the light it has gathered shows as a bright crescent, with a spark on the side towards them
    if (R8.x > 0.0)
    {
        float2 e = float2(0.045 / C0.w, 0.045);
        float3 f = far(uv);
        float2 d = float2(lum(far(uv + float2(e.x, 0))) - lum(far(uv - float2(e.x, 0))), lum(far(uv + float2(0, e.y))) - lum(far(uv - float2(0, e.y))));
        d /= length(d) + 0.004;
        f = f * 2.6 / (1.0 + lum(f) * 2.0);
        float t = dot(lp, d);
        float moon = smoothstep(0.12, 0.72, -t) * (1.0 - smoothstep(0.88, 1.0, q));
        float spark = smoothstep(0.24, 0.05, length(lp - d * 0.5));
        float3 w = tex2Dlod(Near, float4(uv + ouv * 2.4, 0, 0)).rgb;
        col += R8.x * (f * 0.07 * (1.0 - a) + a * (w * 0.8 + f * (0.30 + 2.0 * moon + 1.3 * spark)));
    }
    return float4(saturate(col), 1.0);
}
