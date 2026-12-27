// Generated wallpapers. One pixel shader per motif, used for the still pictures and for the animated ones.
// Each returns light on a black ground, or for `white` how much ink is on a white ground.
cbuffer C : register(b0) { float2 size; float2 at; float time; float seed; float white; float aa; float3 ink; float fine; float2 eye; float fx; float deep; };
Texture2D photo : register(t0);
SamplerState smooth_ : register(s0);

float4 vs(uint n : SV_VertexID) : SV_Position { return float4(n == 2 ? 3 : -1, n == 1 ? 3 : -1, 0, 1); }

static const float PI = 3.14159265;
float h11(float p) { p = frac(p * .1031); p *= p + 33.33; p *= p + p; return frac(p); }
float h21(float2 p) { float3 a = frac(p.xyx * .1031); a += dot(a, a.yzx + 33.33); return frac((a.x + a.y) * a.z); }
float2 h22(float2 p) { float3 a = frac(p.xyx * float3(.1031, .1030, .0973)); a += dot(a, a.yzx + 33.33); return frac((a.xx + a.yz) * a.zy); }
float h31(float3 p) { p = frac(p * .1031); p += dot(p, p.zyx + 31.32); return frac((p.x + p.y) * p.z); }
float3 h33(float3 p) { p = frac(p * float3(.1031, .1030, .0973)); p += dot(p, p.yxz + 33.33); return frac((p.xxy + p.yxx) * p.zyx); }
float noise(float2 p) { float2 i = floor(p), f = p - i; f = f * f * f * (f * (f * 6 - 15) + 10); return lerp(lerp(h21(i), h21(i + float2(1, 0)), f.x), lerp(h21(i + float2(0, 1)), h21(i + 1), f.x), f.y); }
float noise(float3 p) {
    float3 i = floor(p), f = p - i; f = f * f * f * (f * (f * 6 - 15) + 10);
    return lerp(lerp(lerp(h31(i), h31(i + float3(1, 0, 0)), f.x), lerp(h31(i + float3(0, 1, 0)), h31(i + float3(1, 1, 0)), f.x), f.y),
                lerp(lerp(h31(i + float3(0, 0, 1)), h31(i + float3(1, 0, 1)), f.x), lerp(h31(i + float3(0, 1, 1)), h31(i + 1), f.x), f.y), f.z);
}
static const float2x2 TURN = float2x2(.8, .6, -.6, .8);
float fbm(float2 p, int n) { float s = 0, k = .5; [loop] for (int i = 0; i < n; i++) { s += k * noise(p); p = mul(TURN, p) * 2.03 + 17.1; k *= .5; } return s; }
float fbm(float3 p, int n) { float s = 0, k = .5; [loop] for (int i = 0; i < n; i++) { s += k * noise(p); p.xy = mul(TURN, p.xy); p.yz = mul(TURN, p.yz); p = p * 2.03 + 17.1; k *= .5; } return s; }
float2 rot(float2 p, float a) { float c = cos(a), s = sin(a); return float2(c * p.x - s * p.y, s * p.x + c * p.y); }
float rnd(float n) { return h21(float2(n * 7.13 + .5, seed * 3.7 + 1.5)); }

// Stars of very different size, a few of them with a soft halo
float stars(float2 p, float many) {
    if (white > .5) return 0;
    float sum = 0; many *= .42;
    [unroll] for (int k = 0; k < 3; k++) {
        float scale = 26 + k * 38;
        float2 q = p * scale + k * 31.7 + seed, i = floor(q), f = q - i;
        float2 r = h22(i);
        float c = h21(i + 71.3);
        if (c < many) {
            float d = length(f - .2 - .6 * r) / scale;
            float big = pow(h21(i + 9.1), 9);
            float size = .00055 + .0011 * big;
            float light = (.05 + .16 * h21(i + 4.4) + 1.5 * big) * (1 - .3 * k) * (.82 + .18 * sin(time * (.6 + 2 * r.x) + r.y * 40));
            sum += light * (exp(-d * d / (size * size)) + big * .05 * exp(-d / .004));
        }
    }
    return sum;
}
float hit(float3 o, float3 d, float3 c, float r) { float3 q = o - c; float b = dot(q, d), h = b * b - dot(q, q) + r * r; return h < 0 ? -1 : -b - sqrt(h); }

// --- planet: the edge of a world with the sun behind it
float land(float3 n) { float3 q = n * 2.6 + seed; return fbm(q + fbm(q * 1.5, 3) * .55, 8); }
// Filmic: black stays black. On white the lit ball itself is shown, on black only its light.
float curve(float v) { v = max(v, 0); v = saturate(v * (2.51 * v + .03) / (v * (2.43 * v + .59) + .14)); return pow(v, 1 / 2.2); }
float ball(float light, float solid) { return white > .5 ? -solid * (.80 - .74 * curve(light * 1.25)) - .0001 : light; }
float planet(float2 p) {
    float big = 2.35 + .5 * rnd(1), side = rnd(2) < .5 ? -1 : 1;
    float3 c = float3(side * (.18 + .30 * rnd(3)), -big - .06 + .14 * rnd(4), 0);
    float3 sun = normalize(float3(-side * (.55 + .25 * rnd(5)), .30, -.62));
    float3 o = float3(p, 6), d = float3(0, 0, -1);
    float r = length(p - c.xy);
    float2 up = (p - c.xy) / r;
    float facing = saturate(dot(up, normalize(sun.xy)) * .5 + .5);
    float beam = pow(facing, 5);
    float t = hit(o, d, c, big);
    float light;
    if (t > 0) {
        float3 n = (o + d * t - c) / big, m = n;
        m.xz = rot(m.xz, time * .004); m.yz = rot(m.yz, .5);
        float h = land(m), e = .0025;
        float3 g = float3(land(m + float3(e, 0, 0)), land(m + float3(0, e, 0)), land(m + float3(0, 0, e))) - h;
        float3 b = normalize(n - (g / e - dot(g / e, n) * n) * .11);
        float lit = pow(saturate(dot(b, sun) * 1.25 + .16), 1.6);
        float cloud = smoothstep(.44, .72, fbm(m * 5.3 + 7 + time * .0015, 6));
        float sea = smoothstep(.47, .44, h);
        float rim = pow(1 - saturate(n.z), 3.2);
        light = lit * (lerp(.10 + .16 * h, .03, sea) + cloud * .42) * 2.0;
        light += pow(saturate(dot(reflect(-sun, b), float3(0, 0, 1))), 24) * sea * .5;
        light += rim * beam * 1.6;
    } else {
        float a = r - big;
        light = beam * (exp(-a / .010) * 1.7 + exp(-a / .035) * .30 + exp(-a / .11) * .035);
        return white > .5 ? light * .55 : light + stars(p, .34) * (1 - saturate(light * 3));
    }
    return ball(light, saturate((big - r) * size.y * .7));
}

// --- moon: craters of all sizes, lit from the side
float craters(float3 p, float scale, float keep) {
    float3 q = p * scale, i = floor(q);
    float h = 0;
    [loop] for (int n = 0; n < 27; n++) {
        float3 c = i + float3(n % 3, (n / 3) % 3, n / 9) - 1;
        float3 r = h33(c + seed);
        if (r.x + r.y > keep * 2) continue;
        float big = .22 + .30 * r.z;
        float d = length(q - c - .15 - .7 * r.zxy) / big;
        float bowl = smoothstep(1, .15, d), wall = exp(-pow((d - 1) * 4.2, 2));
        h += (wall * .42 - bowl) * big;
    }
    return h / scale;
}
float ground(float3 n, bool sharp) {
    float h = craters(n, 2.1, .30) * .75 + craters(n, 4.7, .42) + craters(n, 10.3, .5) * 1.15;
    if (sharp) h += craters(n, 23, .5) * 1.2 + craters(n, 51, .5) * 1.2;
    return h + (fbm(n * 6 + seed, sharp ? 7 : 4) - .5) * .05;
}
float moon(float2 p) {
    float big = .30 + .08 * rnd(1), side = rnd(2) < .5 ? -1 : 1;
    float2 c = float2(side * (.26 + .22 * rnd(3)), -.02 + .10 * rnd(4));
    float turn = -side * (1.02 + .55 * rnd(5)) + .10 * sin(time * .02);
    float3 sun = normalize(float3(sin(turn), .22, cos(turn)));
    float2 q = (p - c) / big;
    float r = length(q);
    if (r < 1) {
        float3 n = float3(q, sqrt(1 - r * r)), m = n;
        m.xz = rot(m.xz, seed + time * .003); m.xy = rot(m.xy, .3);
        bool sharp = fine > .5;
        float e = sharp ? .0016 : .004, h = ground(m, sharp);
        float3 g = (float3(ground(m + float3(e, 0, 0), sharp), ground(m + float3(0, e, 0), sharp), ground(m + float3(0, 0, e), sharp)) - h) / e;
        g.xy = rot(g.xy, -.3); g.xz = rot(g.xz, -(seed + time * .003));
        float3 b = normalize(n - (g - dot(g, n) * n) * .95);
        float seas = smoothstep(.40, .60, fbm(m * 1.5 + seed * 1.3, 5));
        float lit = saturate(dot(b, sun)) * smoothstep(-.06, .16, dot(n, sun));
        float skin = lerp(.30, .86, seas) * (.86 + .28 * fbm(m * 17, 4));
        float edge = saturate((1 - r) * big * size.y * .7);
        return ball((lit * skin * 1.35 + .0025 * skin) * edge, edge);
    }
    float glow = saturate(dot(q / r, normalize(sun.xy)) * .6 + .5);
    return white > .5 ? 0 : exp(-(r - 1) * 5) * .012 * glow + exp(-(r - 1) * 30) * .04 * glow + stars(p, .30);
}

// --- ringed planet
float ring(float r) {
    if (r < 1.28 || r > 2.32) return 0;
    float x = (r - 1.28) / 1.04;
    float v = .30 + .75 * noise(float2(r * 26, 3.1 + seed)) * noise(float2(r * 71, 8.7)) * 1.7 + .30 * noise(float2(r * 230, 1.7));
    v *= smoothstep(0, .16, x) * lerp(.45, 1, smoothstep(.18, .30, x)) * smoothstep(1, .965, x);
    v *= 1 - .96 * smoothstep(.012, .004, abs(x - .66)) - .9 * smoothstep(.022, .015, abs(x - .665));
    return saturate(v * (1 - .7 * smoothstep(.008, .003, abs(x - .90))));
}
float saturn(float2 p) {
    float side = rnd(1) < .5 ? -1 : 1, k = .215 + .035 * rnd(2);
    float2 c = float2(side * (.06 + .20 * rnd(3)), .01 + .05 * rnd(4));
    float2 q = rot((p - c) / k, side * (.30 + .22 * rnd(5)));
    float tilt = .20 + .16 * rnd(6) + .02 * sin(time * .03);
    // Tilted camera, the rings lie in y = 0
    float3 f = normalize(float3(0, -sin(tilt), -cos(tilt))), u = float3(0, cos(tilt), -sin(tilt)), rgt = float3(1, 0, 0);
    float3 o = rgt * q.x + u * q.y - f * 8, sun = normalize(float3(-side * .86, .30, .52));
    float t = hit(o, f, 0, 1), light = 0, solid = 0;
    float tr = -o.y / f.y;
    float3 a = o + f * tr;
    float rr = length(a.xz), thick = ring(rr);
    float px = 1.4 / (k * size.y);
    if (t > 0) {
        float3 n = o + f * t;
        float y = n.y + .012 * (noise(float3(n.x * 5 + time * .02, n.y * 9, n.z * 5)) - .5);
        float band = .52 + .26 * noise(float2(y * 7, seed)) + .20 * noise(float2(y * 23, 4.4)) + .08 * noise(float2(y * 70, 1.3));
        float lit = pow(saturate(dot(n, sun)), .8);
        float s = -n.y / sun.y;
        float shadow = s > 0 ? 1 - .85 * ring(length((n + sun * s).xz)) : 1;
        solid = saturate((1 - length(q)) / px);
        light = lit * band * shadow * (.55 + .45 * saturate(dot(n, -f))) * 1.1 * solid;
    }
    if (thick > 0 && (t < 0 || tr < t)) {
        float b = dot(a, sun), miss = dot(a, a) - b * b;
        float shadow = b < 0 ? smoothstep(.94, 1.03, sqrt(miss)) : 1;
        float grain = .86 + .28 * noise(a.xz * 60);
        light = lerp(light, thick * grain * (.10 + .90 * shadow) * .80, saturate(thick * 1.25));
        solid = max(solid, saturate(thick * 1.6));
    }
    return white > .5 ? ball(light, solid) : light + stars(p, .26) * (1 - solid);
}

// --- black hole: light is bent on its way past the mass
float disc(float3 h, float r, float2 way) {
    float a = atan2(h.z, h.x), spin = time * .22 * pow(3 / r, 1.5);
    float2 q = float2(cos(a - spin), sin(a - spin)) * 1.0;
    float s = fbm(float3(q * (1.2 + r * .5), r * 2.3 + seed), 5) * .75 + .55 * noise(float3(q * 2.5, r * 11)) * noise(float2(r * 23, 1.3));
    float edge = smoothstep(2.6, 3.3, r) * smoothstep(12.5, 5.5, r);
    // Brighter where it comes towards us
    float speed = dot(normalize(float2(-h.z, h.x)), way) * sqrt(1 / r) * 1.05;
    return edge * pow(s * 1.55, 2.2) * pow(3.4 / r, 1.7) * pow(1 / (1 - speed), 3.2) * 2.3;
}
float hole(float2 p) {
    float side = rnd(1) < .5 ? -1 : 1;
    float2 q = rot(p - float2(side * .22 * rnd(2), .01), side * (.10 + .24 * rnd(3)));
    float tilt = .095 + .10 * rnd(4) + .012 * sin(time * .05);
    float3 o = float3(0, sin(tilt), cos(tilt)) * 26, f = -normalize(o), rgt = float3(1, 0, 0), u = cross(rgt, f);
    float3 v = normalize(f * 1.55 + rgt * q.x + u * q.y), x = o;
    float3 l = cross(x, v);
    float h2 = dot(l, l), light = 0, clear = 1;
    int n = fine > .5 ? 300 : 130;
    [loop] for (int i = 0; i < n; i++) {
        float r2 = dot(x, x), r = sqrt(r2);
        if (r < 1.0) { clear = 0; break; }
        if (r > 30 && dot(x, v) > 0) break;
        float dt = clamp(r * (fine > .5 ? .045 : .10), .03, 1.6);
        if (abs(x.y) < abs(v.y) * dt * 1.5 + .02) dt = min(dt, max(.02, abs(x.y / (v.y + 1e-5)) * .98 + .004));
        float3 old = x;
        v += -1.5 * h2 * x / (r2 * r2 * r) * dt;
        x += v * dt;
        if (old.y * x.y < 0) {
            float3 m = lerp(old, x, old.y / (old.y - x.y));
            float mr = length(m);
            if (mr > 2.4 && mr < 13) { float e = disc(m, mr, normalize(v.xz)); light += e * clear; clear *= exp(-e * 1.6); }
        }
        // Faint gas around the disc
        light += clear * exp(-abs(x.y) * 7) * smoothstep(12, 4, r) * smoothstep(2.4, 3.2, r) * .012 * dt;
    }
    float3 d = normalize(v);
    return light + clear * stars(d.xy * 1.6 + d.z * .3, .30) * .9;
}

// --- silk: folded cloth, dark satin
float fold(float2 p) {
    float t = time * .05;
    p = rot(p, .5 + rnd(1) * 1.6) * (1.05 + .4 * rnd(2)) + rnd(3) * 20;
    [unroll] for (int i = 1; i < 6; i++) {
        float k = i;
        p.x += .62 / k * sin(k * 1.35 * p.y + t * (1 + .3 * k) + rnd(10 + k) * 6);
        p.y += .48 / k * cos(k * 1.55 * p.x - t * (.8 + .2 * k) + rnd(20 + k) * 6);
    }
    return .5 * sin(p.x * 1.7 + p.y * .6) + .22 * sin(p.x * 3.9 - p.y * 1.3 + t) + .07 * sin(p.y * 9 + p.x * 5);
}
float silk(float2 p) {
    float e = .0022, h = fold(p), dx = (fold(p + float2(e, 0)) - h) / e, dy = (fold(p + float2(0, e)) - h) / e;
    float3 n = normalize(float3(-dx * .42, -dy * .42, 1));
    float3 l1 = normalize(float3(-.65, .62, .42)), l2 = normalize(float3(.8, -.25, .35)), v = float3(0, 0, 1);
    float3 tan_ = normalize(cross(n, float3(.35, .94, 0)));
    float th = dot(tan_, normalize(l1 + v)), sheen = pow(sqrt(saturate(1 - th * th)), 42);
    float spec = pow(saturate(dot(n, normalize(l1 + v))), 34) * .75 + pow(saturate(dot(n, normalize(l2 + v))), 22) * .13;
    float diff = saturate(dot(n, l1)) * .085 + pow(1 - n.z, 2.5) * .10;
    float deep = smoothstep(-.85, .75, h);
    float weave = .97 + .03 * h21(floor((p + 3) * size.y));
    float shade = smoothstep(1.15, .15, length(p * float2(.62, .95) - float2((rnd(4) - .5) * .7, 0)));
    return (diff + spec * .62 + sheen * diff * 2.4) * lerp(.02, 1, deep * deep) * weave * shade * .9;
}

// --- dunes
float crest(float x) { float f = frac(x); return f < .66 ? .5 - .5 * cos(PI * f / .66) : pow(1 - (f - .66) / .34, 1.5) * (1 + .5 * (f - .66) / .34); }
float dune(float2 q, bool sharp) {
    float2 w = q + 1.5 * float2(noise(q * .11 + seed), noise(q * .11 + 9 + seed)) + .35 * float2(noise(q * .37 + 5), noise(q * .37 + 31));
    float a = crest(w.x * .150 + .35 * sin(w.y * .23 + seed) + seed) * (.55 + .75 * noise(q * .09 + 3));
    float b = crest(w.x * .37 + w.y * .10 + .6 * sin(w.y * .41) + 2.3) * (.25 + .75 * noise(q * .15 + 17));
    float h = a * 1.75 + b * .42 + .10 * noise(q * .8);
    if (sharp) { float r = q.x * 21 + q.y * 4 + 7 * noise(q * .8) + 2.5 * noise(q * 2.9); h += .0045 * sin(r) * smoothstep(.2, .7, noise(q * .6 + 3)) + .0012 * noise(q * 60); }
    return h;
}
// Light, distance, unused, share of ground
float4 dunes_bake(float2 p) {
    float yaw;
    float3 o = float3(rnd(2) * 40, 0, rnd(3) * 40), d = normalize(float3(p.x, p.y - .13, 1.5));
    float2 best = o.xz; [loop] for (int c = 0; c < 9; c++) { float2 q = o.xz + float2(c % 3, c / 3) * 2.2; if (dune(q, false) > dune(best, false)) best = q; }
    o.xz = best; o.y = dune(o.xz, false) + .85;
    yaw = (rnd(1) - .5) * 1.4;
    d.xz = rot(d.xz, yaw);
    float a = yaw + 1.45;
    float3 sun = normalize(float3(-sin(a), .27, cos(a) * .6 + .25));
    float t = .3, last = .3; bool got = false;
    int n = fine > .5 ? 260 : 110;
    [loop] for (int i = 0; i < n; i++) {
        float3 x = o + d * t;
        float h = x.y - dune(x.xz, false);
        if (h < .0012 * t) { got = true; break; }
        if (t > 34 || x.y > 4.2 && d.y > 0) break;
        last = t; t += max(h * .42, .006 * t);
    }
    if (!got) return 0;
    [loop] for (int j = 0; j < 6; j++) { float m = (last + t) * .5; float3 x = o + d * m; if (x.y < dune(x.xz, false)) t = m; else last = m; }
    float3 x = o + d * t;
    float e = max(.0035, .0012 * t), h = dune(x.xz, true);
    float3 nrm = normalize(float3(h - dune(x.xz + float2(e, 0), true), e, h - dune(x.xz + float2(0, e), true)));
    float shadow = 1, s = .06;
    [loop] for (int k = 0; k < 40; k++) { float3 y = x + sun * s; float g = y.y - dune(y.xz, false); shadow = min(shadow, 9 * g / s + .15); if (shadow < 0 || s > 7) break; s += clamp(g * .7, .05, .5); }
    float lit = saturate(dot(nrm, sun)) * saturate(shadow);
    float grain = .90 + .20 * h21(floor(x.xz * 420));
    return float4(pow(lit, 1.3) * 1.05 * grain + .006 * nrm.y, t, 0, 1);
}
float dunes_mix(float2 p, float4 b) {
    float t = b.w > 0 ? b.y / b.w : 0, far = exp(-t * .085);
    float sky = stars(p + seed, .30) * smoothstep(.0, .35, p.y) + exp(-abs(p.y - .16) * 9) * .012;
    // Sand that the wind carries along the crests
    float2 q = float2(p.x * t, t);
    float blown = smoothstep(.50, .95, noise(float2(q.x * .9 - time * .42, q.y * 1.7)) * .6 + .4 * noise(float2(q.x * 4 - time * 1.3, q.y * 5))) * exp(-t * .06) * smoothstep(1.5, 9, t) * .02;
    return b.x * far + sky * (b.w * (1 - far) * .4 + 1 - b.w) + blown * b.w;
}

// --- mountains in the mist
float hill(float2 p, int n) {
    p *= .23; p += seed * 1.7;
    float s = 0, k = 1; float2 d = 0;
    [loop] for (int i = 0; i < n; i++) {
        float2 c = floor(p), f = p - c, u = f * f * f * (f * (f * 6 - 15) + 10), du = 30 * f * f * (f * (f - 2) + 1);
        float a = h21(c), b = h21(c + float2(1, 0)), g = h21(c + float2(0, 1)), e = h21(c + 1);
        d += du * (float2(b - a, g - a) + (a - b - g + e) * u.yx);
        s += k * (a + (b - a) * u.x + (g - a) * u.y + (a - b - g + e) * u.x * u.y) / (1 + dot(d, d));
        k *= .5; p = mul(TURN, p) * 2;
    }
    return s * 3.6;
}
// Light, distance, height, share of ground
float4 peaks_bake(float2 p) {
    float3 o = float3(rnd(1) * 90, 0, rnd(2) * 90), d = normalize(float3(p.x, p.y - .10, 1.75));
    float2 best = o.xz; float most = -99; [loop] for (int c = 0; c < 36; c++) { float2 g = o.xz + float2(c % 6, c / 6) * 1.9; float s = hill(g, 4) - .5 * max(hill(g + float2(1.5, 2.3), 4), hill(g + float2(-1.5, 2.3), 4)) - .4 * hill(g + float2(0, 2.3), 4); if (s > most) { most = s; best = g; } }
    o.xz = best; o.y = max(hill(o.xz, 5), hill(o.xz + float2(0, 1.2), 5)) + 1.05;
    float side = rnd(3) < .5 ? -1 : 1;
    float3 sun = normalize(float3(side * .80, .42, .10));
    float t = .5, last = .5; bool got = false;
    int n = fine > .5 ? 340 : 130;
    [loop] for (int i = 0; i < n; i++) {
        float3 x = o + d * t;
        float h = x.y - hill(x.xz, fine > .5 ? 7 : 5);
        if (h < .0015 * t) { got = true; break; }
        if (t > 60 || x.y > 8 && d.y > 0) break;
        last = t; t += max(h * .36, .005 * t);
    }
    if (!got) return 0;
    [loop] for (int j = 0; j < 7; j++) { float mid = (last + t) * .5; float3 y = o + d * mid; if (y.y < hill(y.xz, fine > .5 ? 7 : 5)) t = mid; else last = mid; }
    float3 x = o + d * t;
    int q = fine > .5 ? 10 : 7;
    float e = max(.004, .0011 * t), h = hill(x.xz, q);
    float3 nrm = normalize(float3(h - hill(x.xz + float2(e, 0), q), e, h - hill(x.xz + float2(0, e), q)));
    float shadow = 1, s = .1;
    [loop] for (int k = 0; k < 36; k++) { float3 y = x + sun * s; float g = y.y - hill(y.xz, 5); shadow = min(shadow, 10 * g / s + .1); if (shadow < 0 || y.y > 6) break; s += clamp(g * .8, .08, .9); }
    float snow = smoothstep(.36, .66, nrm.y + .20 * (fbm(x.xz * 2.7, 4) - .5) + (x.y - 2.0) * .12);
    float lit = saturate(dot(nrm, sun)) * saturate(shadow);
    float light = lit * lerp(.09, 1.05, snow) + lerp(.003, .018, snow) * nrm.y;
    return float4(light, t, x.y, 1);
}
float peaks_mix(float2 p, float4 b) {
    float side = rnd(3) < .5 ? -1 : 1;
    float2 m = float2(side * (.38 + .25 * rnd(4)), .24 + .10 * rnd(5));
    float disc_ = length(p - m);
    float sky = stars(p, .32) + smoothstep(.0325, .0315, disc_) * .9 + exp(-disc_ * 7) * .05 + exp(-disc_ * 40) * .16;
    if (b.w <= 0) return sky;
    float t = b.y / b.w, y = b.z / b.w;
    // Mist lies in the valleys and drifts
    float mist = 1 - exp(-max(t - 1.5, 0) * .055);
    float2 q = float2(p.x * t * .57, t) * .55 + seed;
    float low = saturate(1 - (y - .7 - .9 * fbm(q + float2(time * .035, time * .012), 4)) / 1.3) * saturate(t * .14);
    return (lerp(b.x / b.w, .030, saturate(mist * .92)) * (1 - low * .6) + low * low * .085) * b.w + sky * (1 - b.w);
}

// --- smoke
float smoke(float2 p) {
    float t = time * .02;
    float2 q = rot(p, rnd(1) * 6.3) * .95 + rnd(2) * 30;
    float2 w = float2(fbm(q * 1.1 + float2(0, -t), 3), fbm(q * 1.1 + float2(5.2 + t * .6, 1.3), 3)) - .44;
    float2 s = q + 1.15 * w;
    // Threads follow the lines of equal height of a slowly changing field
    float f = fbm(s * 1.15 + float2(t * .5, 0), 3), along = fbm(s * .8 + 11 - t, 3) * 2.2;
    float sum = 0;
    [unroll] for (int k = 0; k < 4; k++) {
        float mid = .30 + .105 * k + .03 * sin(t * 2 + k * 2.1), d = (f - mid) / (.040 + .012 * k);
        float veil = exp(-d * d) * (d > 0 ? 1 : exp(d * 2.6));
        float hair = .30 + .95 * noise(float2(f * 210 + k * 9, along * 5)) * noise(float2(f * 74, along * 9 + k * 5)) * 1.8 + .25 * noise(float2(f * 520, along * 7));
        float part = smoothstep(.34, .72, fbm(s * .95 + k * 7.7 + rnd(5) * 9, 3));
        sum += veil * hair * part * (1.05 - .15 * k);
    }
    float where_ = smoothstep(1.05, .12, length((p - float2((rnd(3) - .5) * .7, (rnd(4) - .5) * .25)) * float2(.62, .95)));
    return sum * where_ * .62;
}

// --- a sea of particles
float swell(float2 g) { float t = time * .35; return .30 * sin(g.x * .42 + t + rnd(1) * 6) + .24 * sin(g.y * .55 - t * .8 + g.x * .23 + rnd(2) * 6) + .34 * (noise(g * .20 + seed + t * .10) - .5) * 2 + .06 * sin(g.x * 1.7 + g.y * 1.1 + t * 1.6); }
float waves(float2 p) {
    float sum = 0, cam = 2.05 + .35 * rnd(3), tilt = .02 + .05 * rnd(4);
    float2 q = rot(p, (rnd(5) - .5) * .14);
    int rows = 120;
    float gap = .205;
    [loop] for (int i = 0; i < rows; i++) {
        float z = 2.3 + i * gap, k = 1.25 / z;
        float x = q.x / k, c = round(x / gap);
        // The row can only be near this height
        float mid = (-cam) * k + .42 + tilt;
        if (abs(q.y - mid) > .80 * k + .01) continue;
        {
            float2 g = float2(c * gap, z);
            float h = swell(g);
            float2 s = float2(g.x * k, (h - cam) * k + .42 + tilt);
            float blur = abs(z - 8.5) * .00016;
            float r = .0078 * k + .00042 + blur, d = length(q - s);
            float light = saturate(h * 1.15 + .52);
            sum += (.035 + light * light * light * 1.65) * exp(-d * d / (r * r)) * pow(.0011 / r, .55) * smoothstep(rows * gap + 2, 8, z);
        }
    }
    return sum * smoothstep(1.15, .35, abs(p.x)) * 1.5;
}

// --- liquid metal
float blob(float3 p) {
    float t = time * .16, d = 9, k = .62;
    [unroll] for (int i = 0; i < 6; i++) {
        float3 c = float3(1.35 * sin(t * (.6 + .13 * i) + rnd(i) * 6.3), .72 * sin(t * (.5 + .17 * i) + rnd(i + 10) * 6.3), .6 * cos(t * (.4 + .11 * i) + rnd(i + 20) * 6.3));
        float s = length(p - c) - (.36 + .42 * rnd(i + 30));
        float h = saturate(.5 + .5 * (d - s) / k);
        d = lerp(d, s, h) - k * h * (1 - h);
    }
    return d + .035 * sin(p.x * 3.1 + t * 2) * sin(p.y * 3.7 - t) * sin(p.z * 3.3);
}
// A dark studio with a few soft lamps
float studio(float3 d) {
    float a = smoothstep(.10, .0, abs(d.y - .62 - .10 * d.x) - .10) * smoothstep(.95, .3, abs(d.x + .15));
    float b = smoothstep(.06, .0, abs(d.x - .80) - .035) * smoothstep(.75, .1, abs(d.y - .05));
    float c = smoothstep(.05, .0, abs(d.x + .88) - .02) * smoothstep(.6, .1, abs(d.y + .1));
    return a * 1.9 + b * 1.25 + c * .8 + .05 * saturate(d.y) + .10 * smoothstep(-.45, -1, d.y);
}
float chrome(float2 p) {
    float3 o = float3(0, 0, 4.6), d = normalize(float3(p, -1.62));
    float t = 1.6; bool got = false; float near = 9;
    [loop] for (int i = 0; i < 90; i++) { float h = blob(o + d * t); near = min(near, h / t); if (h < .0012) { got = true; break; } t += h * .85; if (t > 8.5) break; }
    if (!got) return 0;
    float3 x = o + d * t; float2 e = float2(.0022, -.0022);
    float3 n = normalize(e.xyy * blob(x + e.xyy) + e.yyx * blob(x + e.yyx) + e.yxy * blob(x + e.yxy) + e.xxx * blob(x + e.xxx));
    float3 r = reflect(d, n);
    float fres = pow(1 - saturate(-dot(n, d)), 4);
    float occ = saturate(blob(x + r * .45) / .45 * 1.1 + .12);
    // Second bounce: the metal mirrors itself
    float light = studio(r) * occ;
    if (occ < .6) { float3 y = x + r * .5; float3 m = normalize(e.xyy * blob(y + e.xyy) + e.yyx * blob(y + e.yyx) + e.yxy * blob(y + e.yxy) + e.xxx * blob(y + e.xxx)); light += studio(reflect(r, m)) * (.6 - occ) * .7; }
    return light * (.52 + .48 * fres) + fres * .10;
}

// --- ridges: lines over a landscape
float lines(float2 p) {
    float t = time * .06, best = 0;
    int rows = 64, deep = fine > .5 ? 5 : 4;
    float px = 1 / size.y;
    [loop] for (int i = 0; i < rows; i++) {
        // Front to back. A row hides what is behind it.
        float k = (float)i / rows, z = pow(k, .82);
        float base = lerp(-.60, .235, z), wide = lerp(1.0, .56, z);
        float x = p.x / wide, y0 = i * .133;
        float env = exp(-pow((x - (rnd(1) - .5) * .5) * 1.45, 2) * 1.6) * (.35 + .65 * sin(k * PI));
        if (p.y > base + .46 * env + .004) continue;
        float e = .0012;
        #define H(a) (.74 * (1 - exp(-(pow(fbm(float2((a) * 3.1 + seed, y0 * .85 + t), deep) * 1.35, 2.6) * .70 + .006 * noise(float2((a) * 60, i))) / .74)))
        float h = H(x), g = (H(x + e) - h) / e / wide * env * .62;
        float top = base + h * env * .62;
        float d = (p.y - top) / sqrt(1 + g * g);
        float line_ = saturate((.00085 + .0005 * (1 - z)) / px * 1.0 - abs(d) / px + .5);
        float bright = lerp(1.0, .22, z) * (.16 + 1.9 * h * env) * smoothstep(1.02, .72, abs(x));
        if (line_ > 0) { best = max(best, line_ * bright); }
        if (d < 0) { return best + saturate(1 + d / .05) * h * env * .035; }
    }
    return best + stars(p, .20) * .7;
}

// --- a picture that lives. Its alpha says how near something is: 0 the ground, 1 the subject.
// Each effect returns light, for `white` it is ink. `back`: how much of the ground is visible here, so that things pass behind the subject.
// Goes to nothing at the border of a cell, so that no glow is cut off
float room(float2 f) { float2 e = smoothstep(0, .24, min(f, 1 - f)); return e.x * e.y; }
float line_(float x, float w) { return exp(-x * x / (w * w)); }
float rain(float2 p, float back) {
    float v = 0;
    [unroll] for (int k = 0; k < 4; k++) {
        float near = k / 3.0, wide = lerp(74, 22, near), high = lerp(3.6, 1.5, near);
        float2 q = p + eye * .012 * near; q.x += q.y * .10;
        float col = floor(q.x * wide), r = h11(col + k * 31.7);
        float y = q.y * high + time * lerp(2.6, 3.9, near) * (.85 + .3 * r) + r * 17, cell = floor(y), f = y - cell, on = step(h21(float2(col, cell) + k * 7.3), lerp(.36, .13, near));
        float x = (frac(q.x * wide) - .5 - (h21(float2(cell, col)) - .5) * .7) / wide;
        v += on * line_(x, lerp(.0006, .0012, near)) * smoothstep(0, .05, f) * smoothstep(.42, .05, f) * lerp(.10, .30, near) * lerp(back, 1, near);
    }
    return v;
}
float snow(float2 p, float back) {
    float v = 0;
    [unroll] for (int k = 0; k < 5; k++) {
        float near = k / 4.0, s = lerp(15, 3.2, near);
        float2 q = (p + eye * .02 * near) * s + float2(time * .05 * (1 + near) + sin(time * .3 + k) * .25, time * lerp(.55, .42, near)) + k * 19.3, i = floor(q), f = q - i, r = h22(i + k);
        float2 at_ = .5 + .3 * float2(sin(time * (.5 + r.x) + r.y * 6.3), r.y * 2 - 1);
        float big = lerp(.0011, .0062, near) * (.6 + .8 * r.x), d = length(f - at_) / s;
        v += step(r.y, .62) * exp(-d * d / (big * big) * 1.6) * lerp(.72, .26, near) * lerp(back, 1, near);
    }
    return v;
}
// x: light, y: how much it is petal instead of edge
float petals(float2 p, float back) {
    float v = 0;
    [unroll] for (int k = 0; k < 4; k++) {
        float near = k / 3.0, s = lerp(6.5, 2.1, near);
        float2 q = (p + eye * .024 * near) * s + float2(-time * lerp(.20, .16, near), time * lerp(.26, .20, near)) + k * 11.9, i = floor(q), f = q - i, r = h22(i + k * 3.1);
        float2 at_ = .5 + .26 * float2(sin(time * (.45 + .4 * r.x) + r.y * 6.3), cos(time * (.33 + .3 * r.y) + r.x * 6.3));
        float2 d = (f - at_) / s;
        float turn = time * (.5 + r.x) * (r.y > .5 ? 1 : -1) + r.x * 6.3, tip = cos(time * (.8 + .7 * r.y) + r.y * 6.3);
        d = float2(d.x * cos(turn) + d.y * sin(turn), d.y * cos(turn) - d.x * sin(turn));
        float big = lerp(.0052, .0145, near) * (.7 + .5 * r.x);
        d /= big * float2(1, .24 + .42 * abs(tip));
        // Pointed at one end, a notch at the other
        float shape = length(d * float2(1, 1 + .45 * d.x)) + .22 * line_(d.y, .22) * smoothstep(.3, 1, d.x), soft = lerp(.16, .5, near * near);
        v += step(h21(i + 5.5 + k), .42) * smoothstep(1 + soft, 1 - soft, shape) * (.55 + .45 * abs(tip)) * lerp(.60, .34, near) * lerp(back, 1, near);
    }
    return v;
}
float embers(float2 p, float back) {
    float v = 0;
    [unroll] for (int k = 0; k < 4; k++) {
        float near = k / 3.0, s = lerp(8, 3.2, near);
        float2 q = (p + eye * .02 * near) * s + float2(sin(time * .22 + k) * .3 + p.y * .4, -time * lerp(.30, .52, near)) + k * 9.7, i = floor(q), f = q - i, r = h22(i + k);
        float2 at_ = .5 + .24 * float2(sin(time * (.9 + r.x) + r.y * 6.3), sin(time * .5 + r.x * 6.3));
        float d = length(f - at_) / s, big = lerp(.0010, .0024, near) * (.6 + .8 * r.y), beat = .55 + .45 * sin(time * (3 + 5 * r.x) + r.y * 40);
        v += step(h21(i + 2.2), .5) * (exp(-d * d / (big * big)) + .13 * room(f) * exp(-d / (big * 4))) * beat * lerp(back, 1, near) * smoothstep(.62, -.35, p.y);
    }
    return v;
}
float fireflies(float2 p, float back) {
    float v = 0;
    [unroll] for (int k = 0; k < 3; k++) {
        float near = k / 2.0, s = lerp(5, 2.4, near);
        float2 q = (p + eye * .02 * near) * s + k * 23.1 + .2 * float2(sin(time * .05 + k), cos(time * .04)), i = floor(q), f = q - i, r = h22(i + k);
        float2 at_ = .5 + .25 * float2(sin(time * (.18 + .25 * r.x) + r.y * 6.3) , sin(time * (.23 + .2 * r.y) + r.x * 6.3));
        float d = length(f - at_) / s, big = lerp(.0014, .0030, near), beat = smoothstep(.1, 1, sin(time * (.5 + .6 * r.y) + r.x * 6.3));
        v += step(h21(i + 6.1), .55) * (exp(-d * d / (big * big)) + .22 * room(f) * exp(-d / (big * 3.2))) * beat * lerp(back, 1, near);
    }
    return v;
}
float twinkle(float2 p, float back) {
    float v = 0;
    [unroll] for (int k = 0; k < 2; k++) {
        float s = 26 - k * 12;
        float2 q = (p + eye * .004 * (k + 1) + time * float2(.0006, .0002)) * s + k * 41, i = floor(q), f = q - i, r = h22(i);
        float d = length(f - .2 - .6 * r) / s, big = .0008 + .0011 * pow(r.x, 6);
        v += step(h21(i + 1.7), .34) * exp(-d * d / (big * big)) * (.35 + .65 * r.y) * (.65 + .35 * sin(time * (.7 + 2 * r.x) + r.y * 40));
    }
    // One falls now and then
    float n = floor(time / 11), t = frac(time / 11) * 11;
    float2 a = float2(h11(n + .3) * 1.5 - .6, .5 - .3 * h11(n + 7.7)), way = normalize(float2(-1, -.32 - .4 * h11(n + 3.1))), d = p - a - way * t * 1.25;
    float along = dot(d, -way), side = dot(d, float2(way.y, -way.x));
    v += step(t, 1.3) * smoothstep(1.3, .5, t) * line_(side, .0011) * smoothstep(-.002, .004, along) * exp(-max(along, 0) * 9) * .9;
    return v * back;
}
float mist(float2 p, float back) {
    float2 q = p * float2(1.5, 3.4) + float2(time * .035, 0) + eye * .03;
    // Bends itself, which looks like slow air
    float2 w = float2(noise(q * 1.3 + time * .03), noise(q * 1.3 + 9.2 - time * .025)) - .5;
    q += w * 1.6;
    float v = noise(q) * .5 + noise(q * 2.1 + time * .02) * .26 + noise(q * 4.3 - time * .03) * .15 + noise(q * 8.9) * .09;
    return smoothstep(.34, .86, v) * smoothstep(.16, -.46, p.y) * lerp(.35, 1, back);
}

float3 still(float2 p) {
    float2 wide = float2(size.x / size.y, 1);
    float t = time;
    int how = (int)(fx + .5);
    float2 sway = float2(sin(t * .071) + .5 * sin(t * .113 + 1), .6 * sin(t * .089 + 2)) * .0042;
    float zoom = 1.026 + .008 * sin(t * .053);
    float2 q = p / zoom + sway, uv = float2(q.x, -q.y) / wide + .5;
    float near = photo.SampleLevel(smooth_, uv, 0).a;
    // What is near moves more. The depth is soft, so nothing tears.
    float2 pull = (eye * .0105 + sway * .8) * deep * (near - .3);
    // Breath
    pull.y += deep * near * .0011 * sin(t * .9) * smoothstep(-.5, .3, p.y);
    if (how == 8) { float low = smoothstep(.12, -.30, p.y); pull += float2(sin(p.y * 62 + t * 1.5) + .6 * sin(p.y * 117 - t * 2.1 + p.x * 9), .5 * sin(p.x * 31 + t * 1.2)) * .0016 * low * (1 - .6 * near); }
    if (how == 9) { float2 g = p * 2.1; pull += (float2(noise(g + float2(t * .06, 0)), noise(g + float2(7.7, -t * .05))) - .5) * .026; }
    uv += float2(pull.x, -pull.y) / wide;
    float3 c = pow(photo.SampleLevel(smooth_, uv, 0).rgb, 2.2);
    near = lerp(near, photo.SampleLevel(smooth_, uv, 0).a, .5);
    float l = dot(c, .333), hi = max(c.r, max(c.g, c.b)), sat = hi > .002 ? (hi - min(c.r, min(c.g, c.b))) / hi : 0, back = 1 - smoothstep(.22, .62, near);
    // Bright parts glow in and out
    if (white < .5) { c *= 1 + .06 * sin(t * .31) * smoothstep(.15, .8, l); }
    if (how == 0) { return c; }
    float v = 0;
    float3 tone = lerp(1, ink, .35);
    [branch] switch (how) {
    case 2: v = rain(p, back); tone = 1; break;
    case 3: v = snow(p, back); tone = 1; break;
    case 4: v = petals(p, back); tone = lerp(1, ink, .55); break;
    case 5: v = embers(p, back) * 1.5; tone = float3(1, .36, .07); break;
    case 6: v = twinkle(p, back); tone = lerp(1, ink, .15); break;
    case 7: v = fireflies(p, back); tone = float3(1, .80, .30); break;
    case 10: v = mist(p, back) * (.022 + .10 * smoothstep(0, .08, l)); tone = lerp(1, ink, .2); break;
    case 11: {
        // Signs that flicker, each part of the picture in its own time, and rain
        float2 g = floor(p * 3.5); float r = h21(g), n = noise(float2(t * (5 + 8 * r), r * 50));
        c *= 1 + smoothstep(.45, .9, sat) * smoothstep(.05, .4, hi) * (.16 * sin(t * (.8 + r) + r * 20) - .55 * step(.86, r) * step(.70, n));
        v = rain(p, back) * .8; break; }
    case 12: {
        // Light that passes over it every ten seconds
        float at_ = frac(t / 10) * 4.4 - 2.2, d = p.x + p.y * .45 - at_;
        c *= 1 + (white > .5 ? 0 : .95) * exp(-d * d * 14) * smoothstep(.004, .10, l); break; }
    default: break;
    }
    if (how == 1 || how == 8 || how == 9 || how == 12) {
        [unroll] for (int k = 0; k < 3; k++) {
            float scale = 3.2 + k * 2.6;
            float2 g = (p + sway * (3 + 2 * k) + eye * .006 * (3 - k)) * scale + float2(t * .020 * (1 + .4 * k), -t * .034 * (1 + .3 * k)) * scale * .22 + k * 13.7, i = floor(g), f = g - i, r = h22(i);
            float2 at_ = .5 + .32 * float2(sin(t * (.12 + .2 * r.x) + r.y * 30), cos(t * (.10 + .2 * r.y) + r.x * 30));
            float d = length(f - at_) / scale, big = .0009 + .0016 * h21(i + 3) ;
            v += step(h21(i + 8.8), .55) * exp(-d * d / (big * big)) * (.35 + .65 * sin(t * (.25 + r.x * .5) + r.y * 20) * .5 + .3) * .16 * (how == 1 ? 1 : .5);
        }
    }
    if (white < .5) { return c + v * tone; }
    // On white it is ink: petals and sparks in their colour, everything else grey
    float3 dark = how == 4 ? lerp(float3(.93, .55, .62), ink, .5) * .85 : how == 5 ? float3(.80, .30, .10) : .42;
    return lerp(c, c * dark, saturate(v * (how == 10 ? 1.6 : 1.9)));
}

float3 done(float v, float2 px) {
    float dirt = (h21(px + 3.3) - h21(px.yx + 7.7)) / 255 * step(.004, v);
    float3 c = white > .5 ? lerp(1, .10 * ink, v * .92) : v * lerp(ink, 1, v * v * v * .6);
    return saturate(c + dirt);
}
#define MOTIF(NAME) float4 ps_##NAME(float4 s : SV_Position) : SV_Target { float2 px = s.xy + at - .5; float v = 0; int n = (int)aa; [loop] for (int i = 0; i < n * n; i++) { float2 q = px + (float2(i % n, i / n) + .5) / n; float l = NAME(float2(q.x - size.x * .5, size.y * .5 - q.y) / size.y); v += l < 0 ? -l : curve(min(l, 6)); } return float4(done(v / (n * n), px), 1); }
MOTIF(planet) MOTIF(moon) MOTIF(saturn) MOTIF(hole) MOTIF(silk) MOTIF(smoke) MOTIF(waves) MOTIF(chrome) MOTIF(lines)
// Landscapes: the costly part is kept in a texture, and only the rest is drawn in every frame
#define BAKED(NAME) float NAME(float2 p) { return NAME##_mix(p, NAME##_bake(p)); } MOTIF(NAME) \
    float4 ps_bake_##NAME(float4 s : SV_Position) : SV_Target { float4 v = 0; int n = (int)aa; [loop] for (int i = 0; i < n * n; i++) { float2 q = s.xy - .5 + (float2(i % n, i / n) + .5) / n; v += NAME##_bake(float2(q.x - size.x * .5, size.y * .5 - q.y) / size.y); } return v / (n * n); } \
    float4 ps_mix_##NAME(float4 s : SV_Position) : SV_Target { float l = NAME##_mix(float2(s.x - size.x * .5, size.y * .5 - s.y) / size.y, photo.Load(int3(s.xy, 0))); return float4(done(l < 0 ? -l : curve(min(l, 6)), s.xy), 1); }
BAKED(dunes) BAKED(peaks)
float4 ps_still(float4 s : SV_Position) : SV_Target { float2 q = s.xy + at; float3 c = pow(saturate(still(float2(q.x - size.x * .5, size.y * .5 - q.y) / size.y)), 1 / 2.2); return float4(c + (h21(s.xy) - .5) / 255 * step(.004, c.g), 1); }
