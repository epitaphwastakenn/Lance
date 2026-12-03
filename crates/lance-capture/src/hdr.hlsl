Texture2D<float4> source : register(t0);

cbuffer Params : register(b0)
{
    float whiteScale;
    float3 padding;
};

float4 vsMain(uint id : SV_VertexID) : SV_Position
{
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

float3 encodeSrgb(float3 c)
{
    float3 low = c * 12.92;
    float3 high = 1.055 * pow(max(c, 0.0031308), 1.0 / 2.4) - 0.055;
    return lerp(low, high, step(0.0031308, c));
}

float4 psMain(float4 position : SV_Position) : SV_Target
{
    float3 c = max(source.Load(int3(position.xy, 0)).rgb * whiteScale, 0.0);
    float peak = max(c.r, max(c.g, c.b));
    c /= max(peak, 1.0);
    return float4(encodeSrgb(saturate(c)), 1.0);
}
