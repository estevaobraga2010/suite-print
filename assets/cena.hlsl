// The living background of the home screen: orange glass plates in 3D, and the
// two fluted sheets over them. Compiled by tools\shaders.ps1 into cena.cso,
// vidro.cso and tela.cso, which the application embeds.
cbuffer Frame : register(b0) {
    float4 Spot;     // centre of the front plate in pixels, unit in pixels, viewfinder x
    float4 Ball;     // colour, size
    float4 Look;     // place of the ball (xy), growth of the camera and of the mark
    float4 Wave;     // colour of the wave of light, number of sheets
    float4 X, Y, N;  // axes of the plates
    float4 View;     // size in pixels, pixels per logical unit, viewfinder y
    float4 D[13];    // depth, presence, light of the wave, age
    float4 E[13];    // brightness, size
    float4 B[4];     // sheets: x, y, w, h in logical units
    float4 C[4];     // their tint and its strength
    float4 M[4];     // radius, flutes, strength of the flutes, blur
};
Texture2D A : register(t0);
SamplerState S : register(s0);

float4 tela(uint i : SV_VertexID) : SV_Position {
    return float4(i == 1 ? 3 : -1, i == 2 ? -3 : 1, 0, 1);
}
float rnd(float2 p) { return frac(sin(dot(p, float2(12.9898, 78.233))) * 43758.5453); }

static const float3 l = float3(-.4037, .6863, .6055);
float luz(float3 d) {
    float a = smoothstep(.55, .62, d.y) * (1 - smoothstep(.6, .75, abs(d.x + .15)));
    float b = smoothstep(.60, .70, -d.x) * (1 - smoothstep(.4, .55, abs(d.y))) * .55;
    return a + b + .12 + .18 * d.y;
}
float3 revela(float3 b) {
    b /= 1 + max(max(b.r, b.g), b.b) * .12;
    return pow(saturate(b), .4545);
}
float caixa(float2 p, float2 h, float r) {
    p = abs(p) - h + r;
    return length(max(p, 0)) + min(max(p.x, p.y), 0) - r;
}
// The four corners of a viewfinder.
float marca(float2 p) {
    p /= Look.w;
    float d = abs(caixa(p, float2(.40, .40), .16)) - .046;
    float2 a = abs(p);
    a = a.x < a.y ? a.yx : a;
    float2 e = float2(d, .185 - a.y) + .03;
    return (min(max(e.x, e.y), 0) + length(max(e, 0)) - .03) * Look.w;
}
float fora(float lado, float raio, float d) { return 1 - smoothstep(lado, raio, d); }

float4 cena(float4 at : SV_Position) : SV_Target {
    float2 uc = float2(-.635, .18);
    float2 u = uc + float2(at.x - Spot.x, Spot.y - at.y) / Spot.z;
    float3 ro = float3(0, 0, 5.4), rd = normalize(float3(uc + (u - uc) / Look.z, -2.7));
    float2 g0 = (u - float2(-.35, .22)) * float2(.9, 1.2);
    float3 c = float3(.0035, .0009, .0012) + float3(.085, .010, .006) * exp(-dot(g0, g0) * 2.2);
    const float2 H = float2(1.02, .655);
    const float3 P = float3(-1.27, .36, 0);
    float aa = 2.2 / Spot.z / Look.z;
    for (int i = 12; i >= 0; i--) {
        float viva = D[i].y;
        float t = saturate(D[i].w / 11);
        float3 Q = P + (X.xyz * .545 + Y.xyz * .10 - N.xyz * .20) * D[i].x;
        float k = dot(Q - ro, N.xyz) / dot(rd, N.xyz);
        float3 v = ro + rd * k - Q;
        float2 q = float2(dot(v, X.xyz), dot(v, Y.xyz));
        q /= E[i].y;
        float d = caixa(q, H, .17) * E[i].y;
        // Soft shadow of this plate on the one behind it.
        c *= 1 - .42 * fora(-.02, .20, caixa(q - float2(.05, -.07), H, .17)) * step(0, d) * viva;
        float a = fora(-aa, aa, d) * viva;
        float3 b = t < .4 ? lerp(float3(1, .225, .014), float3(1, .070, .012), t / .4)
                          : lerp(float3(1, .070, .012), float3(.20, .004, .030), (t - .4) / .6);
        float g = saturate(.5 + q.y * .55 - q.x * .28);
        float dentro = smoothstep(-.16, 0, d), fio = smoothstep(-.020, -.006, d);
        float claro = max(dot(normalize(q / H + 1e-4), normalize(float2(-.5, .85))), 0);
        float3 vidro = c * lerp(1, b, .55) * .85 + b * (.30 + .62 * g * g) * (1 - .35 * t)
                     + (i == 0 ? float3(.26, .045, .004) : 0) + b * dentro * dentro * (.20 + .5 * claro);
        vidro += lerp(b, float3(1, .80, .60), .75) * fio * (.16 + 1.1 * claro * claro) * (1 - .6 * t);
        vidro *= E[i].x;
        vidro = lerp(vidro, Wave.rgb * (.75 + .5 * g), clamp(D[i].z * (.30 + .25 * g + .45 * dentro * dentro + .4 * fio), 0, .92));
        if (i == 0) {
            float faixa = q.x * .8 + q.y * .6 + N.x * 1.6 - .62;
            vidro += float3(1, .72, .5) * .085 * fora(-.02, .02, abs(faixa) - .17)
                   + float3(1, .72, .5) * .05 * fora(-.02, .02, abs(faixa - .30) - .05);
            float2 g2 = q - float2(Spot.w, View.w);
            vidro *= 1 - .50 * fora(-.05, .07, marca(g2 - float2(.035, -.055)));
            float r = .165 * Ball.w;
            vidro *= 1 - .62 * fora(r - .08, r + .10, length(q - Look.xy - float2(.06, -.09)));
            float m = marca(g2);
            float2 e = float2(.004, 0);
            float2 gd = float2(marca(g2 + e.xy) - marca(g2 - e.xy), marca(g2 + e.yx) - marca(g2 - e.yx)) / .008;
            float3 nm = normalize(N.xyz + (X.xyz * gd.x + Y.xyz * gd.y) * smoothstep(-.040, 0, m) * 1.5);
            float df = max(dot(nm, l), 0), fr = pow(saturate(1 - max(dot(nm, -rd), 0)), 4);
            float3 po = float3(1, .90, .80) * (.46 * float3(1, .86, .78) + .92 * df) + luz(reflect(rd, nm)) * (.05 + .6 * fr);
            vidro = lerp(vidro, po, fora(-aa, aa, m));
        }
        c = lerp(c, vidro, a);
    }
    float r = .165 * Ball.w * E[0].y;
    float3 O = P + (X.xyz * Look.x + Y.xyz * Look.y) * E[0].y + N.xyz * .15, m = O - ro;
    float h = dot(m, rd), k = length(m - rd * h);
    float al = fora(r - aa, r + aa * .3, k);
    if (al > 0) {
        float3 n = normalize(ro + rd * (h - sqrt(max(r * r - k * k, 0))) - O);
        float df = max(dot(n, l), 0), face = saturate(1 - max(dot(n, -rd), 0));
        c = lerp(c, Ball.rgb * (float3(.30, .24, .22) + .85 * df) + float3(1, .20, .03) * .30 * max(dot(n, -N.xyz), 0)
            + float3(.5, .09, .01) * face * face * (1 - df) + luz(reflect(rd, n)) * (.06 + .7 * pow(face, 4)), al);
    }
    return float4(revela(c) + (rnd(at.xy * .65) - .5) * .010, 1);
}

float sd(float2 p, float4 b, float r) {
    float2 h = b.zw * .5, q = abs(p - b.xy - h) - h + r;
    return min(max(q.x, q.y), 0) + length(max(q, 0)) - r;
}
float3 T(float2 p, float lod) { return A.SampleLevel(S, p * View.z / View.xy, lod).rgb; }
float3 blur(float2 p, float r) {
    float lod = max(0, log2(r * View.z / 4)), a = rnd(p) * 6.283;
    float3 s = 0;
    for (int i = 0; i < 24; i++) {
        float f = (i + .5) / 24, t = i * 2.39996 + a;
        s += T(p + float2(cos(t), sin(t)) * sqrt(f) * r, lod);
    }
    return s / 24;
}
float4 vidro(float4 at : SV_Position) : SV_Target {
    float2 p = at.xy / View.z;
    float3 c = T(p, 0);
    int i, n = (int)Wave.w;
    for (i = 0; i < n; i++) {
        float s = sd(p - float2(0, 14), B[i], M[i].x);
        c *= 1 - .30 * fora(-14, 30, s) * step(0, sd(p, B[i], M[i].x));
    }
    [loop] for (i = 0; i < n; i++) {
        float r = M[i].x, d = sd(p, B[i], r);
        [branch] if (d <= 1) {
            float2 e = float2(.5, 0);
            float2 nn = normalize(float2(sd(p + e.xy, B[i], r) - sd(p - e.xy, B[i], r), sd(p + e.yx, B[i], r) - sd(p - e.yx, B[i], r)) + 1e-5);
            float b = saturate(1 + d / 36);
            float2 q = p - nn * b * b * b * 60;
            float w = B[i].z / floor(B[i].z / 21), t = frac((p.x - B[i].x) / w) - .5;
            q.x -= t * 96;
            float3 g = blur(q, M[i].w);
            float sh = (t * .12 + .05 * pow(abs(t) * 2, 6)) * M[i].z;
            g = lerp(g, C[i].rgb, C[i].a) + sh;
            float L = dot(nn, normalize(float2(-.55, -.85)));
            float up = max(L, 0), down = max(-L, 0);
            g += smoothstep(-2.2, -.7, d) * (.13 + .60 * up * up + .26 * down * down) + b * b * .05 * up;
            c = lerp(c, g, 1 - smoothstep(-.6, .5, d));
        }
    }
    return float4(c + (rnd(p * 1.7) - .5) * .012, 1);
}
