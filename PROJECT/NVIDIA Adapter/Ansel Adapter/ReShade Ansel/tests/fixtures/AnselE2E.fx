// Test-owned ReShade effect; never deployed into a game.
uniform float Strength <
    ui_label = "Strength";
    ui_type = "slider";
    ui_min = 0.0;
    ui_max = 1.0;
    ui_step = 0.01;
> = 0.25;
void VS(uint id : SV_VertexID, out float4 pos : SV_Position)
{
    float2 uv = float2(id == 1 ? 2.0 : 0.0, id == 2 ? 2.0 : 0.0);
    pos = float4(uv * float2(2, -2) + float2(-1, 1), 0, 1);
}
float4 PS(float4 pos : SV_Position) : SV_Target
{
    return float4(Strength, 0.25, 0.75, 1.0);
}
technique FixtureTint
{
    pass { VertexShader = VS; PixelShader = PS; }
}
