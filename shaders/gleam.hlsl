// Softens a picture: with no steps a plain average of four spots, otherwise a bell-shaped blur along one direction.
sampler2D Input : register(s0);
float4 K0 : register(c0);   // one step in x and y; how many steps to each side; how wide the bell is
float4 main(float2 uv : TEXCOORD0) : COLOR0
{
    if (K0.z < 0.5)
    {
        float2 a = K0.xy, b = float2(K0.x, -K0.y);
        return (tex2Dlod(Input, float4(uv + a, 0, 0)) + tex2Dlod(Input, float4(uv - a, 0, 0)) + tex2Dlod(Input, float4(uv + b, 0, 0)) + tex2Dlod(Input, float4(uv - b, 0, 0))) * 0.25;
    }
    float4 s = 0.0; float n = 0.0;
    [loop] for (int i = -9; i <= 9; i++) { if (abs(i) > K0.z) continue; float k = i / K0.w, w = exp(-0.5 * k * k); s += tex2Dlod(Input, float4(uv + K0.xy * i, 0, 0)) * w; n += w; }
    return s / n;
}
