use glow::HasContext;
use std::sync::{Arc, Mutex};

const FULLSCREEN_VERT_BODY: &str = r#"
out vec2 v_uv;
void main() {
    vec2 pos = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
    v_uv = pos * 0.5 + 0.5;
    gl_Position = vec4(pos, 0.0, 1.0);
}
"#;

const SILK_FRAG_BODY: &str = r#"
in vec2 v_uv;
out vec4 out_color;

uniform vec2  u_res;
uniform float u_time;
uniform vec2  u_mouse;
uniform vec3  u_bg;
uniform vec3  u_c1;
uniform vec3  u_c2;
uniform vec3  u_c3;
uniform float u_intensity;
uniform float u_wave_alpha;
uniform float u_wave_amp;
uniform float u_shift;
uniform float u_is_light;
uniform float u_mote_boost;
uniform vec3  u_mote_col;

float hash21(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(p.x * p.y);
}

// Smooth analytic 2D flow field for velvety layered silk drapery folds
float silk_folds(vec2 p, float t, float shift) {
    vec2 q = p;
    q.x += 0.24 * sin(q.y * 2.1 + t * 0.42 + shift * 0.7);
    q.y += 0.18 * cos(q.x * 1.7 - t * 0.34 - shift * 0.5);
    float f1 = sin(q.x * 2.35 + q.y * 1.45 + t * 0.48 + shift);
    float f2 = sin(q.x * 1.35 - q.y * 2.15 - t * 0.36 + 1.8);
    float f3 = cos(q.x * 3.10 - q.y * 1.10 + t * 0.28 + 3.1);
    float veil = 0.5 + 0.5 * (f1 * 0.52 + f2 * 0.33 + f3 * 0.15);
    return smoothstep(0.18, 0.92, veil);
}

void main() {
    vec2 uv = vec2(v_uv.x, 1.0 - v_uv.y);
    float aspect = u_res.x / max(1.0, u_res.y);
    vec2 p = vec2((uv.x - 0.5) * aspect, uv.y - 0.5);

    vec2 mouse_off = vec2((u_mouse.x - 0.5) * 0.085 * aspect, (u_mouse.y - 0.42) * 0.085);
    vec2 center = vec2(0.0, -0.09) + mouse_off;

    // 1. Soft domain-warped velvet silk veil folds (subtle sculptural drapery)
    float folds = silk_folds(p - mouse_off * 0.45, u_time, u_shift);
    float folds_fine = silk_folds(p * 1.55 + vec2(0.7, -0.4), u_time * 0.75 + 2.1, u_shift);

    // 2. Three asymmetric drifting Solstice silk orbs (elliptical organza bloom)
    vec2 o0 = center + vec2(cos(u_time * 0.88 + u_shift) * 0.24 * aspect, sin(u_time * 0.74) * 0.14);
    vec2 o1 = center + vec2(cos(u_time * 0.65 + 2.35) * 0.28 * aspect, sin(u_time * 0.70 + 1.15) * 0.17);
    vec2 o2 = center + vec2(sin(u_time * 0.92 + 4.20) * 0.21 * aspect, cos(u_time * 0.58) * 0.15);

    vec2 e0 = (p - o0) * vec2(0.84, 1.14);
    vec2 e1 = (p - o1) * vec2(0.92, 1.08);
    vec2 e2 = (p - o2) * vec2(1.06, 0.90);

    float d0 = length(e0) / (0.46 * aspect);
    float d1 = length(e1) / (0.42 * aspect);
    float d2 = length(e2) / (0.37 * aspect);

    float g0 = exp(-d0 * d0 * 2.45) * (0.76 + 0.44 * folds);
    float g1 = exp(-d1 * d1 * 2.55) * (0.76 + 0.42 * folds_fine);
    float g2 = exp(-d2 * d2 * 2.75) * (0.78 + 0.36 * (1.0 - folds));

    // Gentle stage halo centered behind the pebble so it sits on an illuminated editorial stage
    float stage_r = length((p - vec2(0.0, -0.10)) * vec2(0.85, 1.15));
    float stage_glow = exp(-stage_r * stage_r * 2.2);

    // Subtle radial atmospheric vignette
    float vig_d = length(vec2((uv.x - 0.5) * 1.12, (uv.y - 0.48) * 1.18));
    float vig = smoothstep(0.18, 1.12, vig_d);

    // --- DARK VELVET DUSK ---
    vec3 dark_base = u_bg * (1.0 - vig * 0.32);
    vec3 silk_sheen_dark = mix(u_c1, u_c2, folds_fine) * (folds * folds * 0.038 * (0.45 + u_intensity * 1.4));
    vec3 aura_dark = (u_c1 * g0 * 0.94 + u_c2 * g1 * 0.84 + u_c3 * g2 * 0.68) * u_intensity * 0.98;
    aura_dark += mix(u_c1, u_c3, 0.5) * stage_glow * (0.022 + u_intensity * 0.085);
    aura_dark += silk_sheen_dark;
    vec3 col_dark = 1.0 - (1.0 - dark_base) * (1.0 - clamp(aura_dark, 0.0, 0.82));

    // --- LIGHT SUNLIT ALABASTER / MORNING PORCELAIN ---
    // Warm sunlit highlight near upper-center + airy translucent watercolor-silk mood washes
    vec3 light_base = u_bg;
    light_base = mix(light_base, vec3(0.996, 0.992, 0.982), stage_glow * 0.50);
    light_base = mix(light_base, u_bg * vec3(0.952, 0.944, 0.930), vig * 0.58);

    float w0 = clamp(g0 * u_intensity * 1.08, 0.0, 0.44);
    float w1 = clamp(g1 * u_intensity * 0.94, 0.0, 0.38);
    float w2 = clamp(g2 * u_intensity * 0.86, 0.0, 0.34);
    // Keep watercolor washes luminous & pastel so dark ink typography stays crisp
    vec3 pastel1 = mix(u_c1, vec3(1.0, 0.995, 0.985), 0.26);
    vec3 pastel2 = mix(u_c2, vec3(1.0, 0.992, 0.980), 0.30);
    vec3 pastel3 = mix(u_c3, vec3(1.0, 0.995, 0.988), 0.28);
    vec3 col_light = mix(light_base, pastel1, w0);
    col_light = mix(col_light, pastel2, w1);
    col_light = mix(col_light, pastel3, w2);
    // Delicate sunlit silk fold highlight
    col_light = mix(col_light, vec3(1.0, 0.996, 0.988), folds * folds * 0.12);

    vec3 col = mix(col_dark, col_light, u_is_light);

    // 3. Three braided gossamer silk light ribbons (whisper-alive in idle, luminous when connected)
    float ribbon_vis = max(u_wave_alpha, mix(0.055, 0.065, u_is_light));
    if (ribbon_vis > 0.002) {
        float env = pow(max(1e-5, sin(clamp(uv.x, 0.0, 1.0) * 3.14159265)), 1.35);
        for (int k = 0; k < 3; k++) {
            float fk = float(k);
            float base_y = 0.375 + fk * 0.048;
            float freq = 3.2 + fk * 0.85;
            float speed = 1.15 - fk * 0.18;
            float phase = fk * 1.95 + u_shift * 0.55;
            float harmonic = sin(uv.x * freq + u_time * speed + phase)
                           + 0.32 * sin(uv.x * (freq * 1.85) - u_time * (speed * 0.72) + fk * 2.4);
            float amp = mix(0.014, u_wave_amp, clamp(u_wave_alpha * 3.5, 0.0, 1.0));
            float wave_y = base_y + harmonic * amp * env;

            float dist_px = abs(uv.y - wave_y) * u_res.y;
            float core = exp(-dist_px * mix(0.75, 0.58, fk * 0.4));
            float halo = exp(-dist_px * 0.13) * 0.26;
            float silk_sheen = exp(-dist_px * 0.045) * 0.065;

            vec3 wcol = (k == 0) ? u_c1 : ((k == 1) ? u_c2 : mix(u_c3, u_c1, 0.45));
            // Slightly brighter specular crest along the wave center
            vec3 crest_col = mix(wcol, vec3(1.0), mix(0.32, 0.14, u_is_light) * core);
            float layer_w = (k == 2) ? 0.62 : 1.0;
            float alpha = (core * 0.92 + halo + silk_sheen) * ribbon_vis * layer_w * env;

            if (u_is_light < 0.5) {
                col = 1.0 - (1.0 - col) * (1.0 - clamp(crest_col * alpha * 1.15, 0.0, 0.78));
            } else {
                vec3 light_wcol = mix(wcol, u_mote_col, 0.38);
                col = mix(col, light_wcol, clamp(alpha * 0.85, 0.0, 0.55));
            }
        }
    }

    // 4. Two-layer depth-parallax twinkling atmospheric light motes
    if (u_mote_boost > 0.01) {
        float mote_far = 0.0;
        float mote_near = 0.0;
        for (int i = 0; i < 28; i++) {
            float fi = float(i);
            bool is_near = (i >= 16);
            float seed_x = hash21(vec2(fi * 1.17, 3.71));
            float seed_y = hash21(vec2(fi * 2.31, 7.13));
            float vx = (hash21(vec2(fi, 11.4)) - 0.5) * (is_near ? 0.022 : 0.012);
            float vy = (is_near ? -0.020 : -0.011) - hash21(vec2(fi, 19.8)) * (is_near ? 0.022 : 0.014);
            vec2 parallax = (u_mouse - vec2(0.5, 0.44)) * (is_near ? 0.032 : 0.012);
            vec2 mp = vec2(
                fract(seed_x + u_time * vx - parallax.x),
                fract(seed_y + u_time * vy - parallax.y)
            );
            vec2 diff = (uv - mp) * u_res;
            float d = length(diff);
            float twinkle = 0.42 + 0.58 * sin(u_time * (1.7 + hash21(vec2(fi, 41.2)) * 1.4) + fi * 2.3);
            if (is_near) {
                float r = 2.0 + hash21(vec2(fi, 29.2)) * 2.2;
                mote_near += exp(-d * d / (r * r * 1.15)) * twinkle * 0.55;
            } else {
                float r = 0.9 + hash21(vec2(fi, 29.2)) * 1.1;
                mote_far += smoothstep(r + 0.9, 0.0, d) * twinkle;
            }
        }
        vec3 near_col = mix(u_mote_col, u_c2, 0.35);
        vec3 far_col = mix(u_mote_col, vec3(1.0), mix(0.45, 0.08, u_is_light));
        col = mix(col, near_col, clamp(mote_near * u_mote_boost * 0.48, 0.0, 0.52));
        col = mix(col, far_col, clamp(mote_far * u_mote_boost * 0.46, 0.0, 0.55));
    }

    // 5. Triangular-PDF filmic dither to completely eliminate 8-bit gradient banding
    float n1 = hash21(gl_FragCoord.xy + fract(u_time * 1.7));
    float n2 = hash21(gl_FragCoord.xy * 1.13 + fract(u_time * 2.3 + 0.37));
    float dither = (n1 + n2 - 1.0) / 255.0;
    out_color = vec4(clamp(col + dither, 0.0, 1.0), 1.0);
}
"#;

const PEBBLE_FRAG_BODY: &str = r#"
in vec2 v_uv;
out vec4 out_color;

uniform float u_time;
uniform vec3  u_c1;
uniform vec3  u_c2;
uniform vec3  u_accent;
uniform float u_is_light;
uniform float u_up;
uniform float u_busy;
uniform float u_hover;
uniform float u_scale;

void main() {
    // Centered local coordinates in [-1, 1] inside 280x280 shader box
    vec2 p = (vec2(v_uv.x, 1.0 - v_uv.y) - 0.5) * 2.0;
    float px = max(0.001, abs(dFdx(p.x)));
    float r_len = length(p);
    float ang = (r_len > 1e-5) ? atan(p.y, p.x) : 0.0;

    // Airtight radial + box edge fade so outer bloom & ripples NEVER clip at quad edges
    float box_fade = smoothstep(0.99, 0.78, max(abs(p.x), abs(p.y)));
    float rad_fade = smoothstep(0.99, 0.74, r_len);
    float edge_fade = box_fade * rad_fade;

    // Gentle organic river-stone breathing & morphing (calm idle, alive connected, rhythmic busy)
    float breath = 1.0 + sin(u_time * mix(1.25, 1.85, u_up)) * mix(0.005, 0.009, max(u_up, u_busy));
    float morph_amp = mix(0.009, 0.016, max(u_up, u_busy));
    float speed = mix(0.68, 1.25, u_up) + u_busy * 2.2;
    float deform =
        cos(2.0 * ang + u_time * speed) * morph_amp +
        sin(3.0 * ang - u_time * speed * 0.72) * (morph_amp * 0.44) +
        cos(4.0 * ang + u_time * speed * 0.45) * (morph_amp * 0.14);

    float sc = u_scale * breath;
    float base_r = 0.545 * sc;
    float blob_r = base_r + deform * sc;
    float sdf = r_len - blob_r;

    vec4 col = vec4(0.0);

    // 1. Sculpted dual-layer elevation shadow (warm stone in Light, deep ink in Dark)
    vec2 sp_near = p - vec2(0.0, 0.040);
    vec2 sp_far  = p - vec2(0.0, 0.075);
    float d_near = max(0.0, length(sp_near) - blob_r * 0.97);
    float d_far  = max(0.0, length(sp_far)  - blob_r * 0.94);
    float sh_a = (exp(-d_near * 13.5) * mix(0.32, 0.11, u_is_light)
                + exp(-d_far  *  6.2) * mix(0.24, 0.09, u_is_light))
               * (1.0 - u_up * 0.45) * edge_fade;
    vec3 sh_col = mix(vec3(0.01, 0.015, 0.025), vec3(0.16, 0.12, 0.08), u_is_light);
    col = vec4(sh_col, clamp(sh_a, 0.0, 0.85));

    // 2. Soft chromatic mood aura radiating around the stone
    float bloom_str = mix(0.08, 0.46, u_up) + u_busy * 0.28 + u_hover * 0.14;
    float bloom_tight = exp(-max(0.0, sdf) * 12.0) * 0.52;
    float bloom_wide  = exp(-max(0.0, sdf) * 4.8)  * 0.65;
    float bloom = (bloom_tight + bloom_wide) * bloom_str * edge_fade;
    vec3 bloom_tint = mix(u_c1, u_c2, 0.40 + 0.38 * sin(ang * 1.2 + u_time * 0.62));
    float ba = clamp(bloom * mix(0.95, 0.52, u_is_light), 0.0, 0.86);
    col.rgb = mix(col.rgb, bloom_tint, clamp(ba / max(0.001, col.a + ba), 0.0, 1.0));
    col.a = clamp(col.a + ba * (1.0 - col.a), 0.0, 1.0);

    // 3. Three concentric silk ripples when connected
    if (u_up > 0.01) {
        for (int i = 0; i < 3; i++) {
            float phase = fract(u_time * 0.25 + float(i) / 3.0);
            float ease = 1.0 - pow(max(1e-5, 1.0 - phase), 2.35);
            float rr = mix(base_r * 0.98, 0.94, ease);
            float ring_core = exp(-abs(r_len - rr) / (px * 1.45));
            float ring_halo = exp(-abs(r_len - rr) / (px * 5.6)) * 0.32;
            float fade = pow(max(1e-5, 1.0 - phase), 1.75) * smoothstep(0.0, 0.08, phase) * 0.68 * u_up * edge_fade;
            vec3 rcol = (i == 1) ? u_c2 : ((i == 2) ? u_c1 : u_accent);
            float ra = (ring_core + ring_halo) * fade;
            col.rgb = mix(col.rgb, rcol, clamp(ra, 0.0, 1.0));
            col.a = clamp(col.a + ra * (1.0 - col.a), 0.0, 1.0);
        }
    }

    // 4. Hypnotic orbital comet arc(s): dual fluid arcs when busy, serene silk glint when connected/hovered
    float orbit_vis = max(u_up * 0.52 + u_hover * 0.20, u_busy * 0.98);
    if (orbit_vis > 0.01) {
        float orbit_r = blob_r + 0.036 * sc;
        float orbit_d = abs(r_len - orbit_r);
        float orbit_w = px * mix(1.35, 2.35, u_busy);
        float orbit_core = smoothstep(orbit_w * 1.9, 0.0, orbit_d);
        float orbit_halo = exp(-orbit_d / (px * 5.5)) * 0.28;

        float orbit_speed = mix(0.65, 4.2, u_busy);
        float rel1 = fract((ang - u_time * orbit_speed) / 6.2831853);
        float tail1 = pow(max(1e-5, rel1), mix(2.2, 4.4, u_busy));
        float head1 = smoothstep(0.94, 1.0, rel1) * 0.65;
        vec3 ocol1 = mix(u_c1, u_c2, rel1);
        float oa1 = (orbit_core + orbit_halo) * (tail1 + head1) * clamp(orbit_vis, 0.0, 1.0) * edge_fade;

        // Secondary opposite shimmer arc while connecting
        float oa2 = 0.0;
        vec3 ocol2 = u_c2;
        if (u_busy > 0.02) {
            float rel2 = fract((ang + 3.14159265 - u_time * orbit_speed * 0.92) / 6.2831853);
            float tail2 = pow(max(1e-5, rel2), 4.6);
            float head2 = smoothstep(0.95, 1.0, rel2) * 0.45;
            ocol2 = mix(u_c2, u_accent, rel2);
            oa2 = (orbit_core + orbit_halo) * (tail2 + head2) * u_busy * 0.72 * edge_fade;
        }

        float oa = clamp(oa1 + oa2, 0.0, 0.95);
        vec3 ocol = mix(ocol1, ocol2, clamp(oa2 / max(0.001, oa1 + oa2), 0.0, 1.0));
        col.rgb = mix(col.rgb, ocol, clamp(oa, 0.0, 1.0));
        col.a = clamp(col.a + oa * (1.0 - col.a), 0.0, 1.0);
    }

    // 5. Sculptural 3D Glass / Polished River-Stone Body
    float body_mask = smoothstep(px * 1.2, -px * 1.2, sdf);
    if (body_mask > 0.001) {
        vec2 local = p / max(0.001, blob_r);
        float r2 = clamp(dot(local, local), 0.0, 0.998);
        float dome_z = sqrt(1.0 - r2);
        vec3 N = normalize(vec3(local * 0.88, max(0.18, dome_z)));

        // Studio key light (top-left) + warm rim bounce light (bottom-right)
        vec3 V  = vec3(0.0, 0.0, 1.0);
        vec3 L1 = normalize(vec3(-0.46, -0.58, 0.67));
        vec3 H1 = normalize(L1 + V);
        vec3 L2 = normalize(vec3(0.48, 0.56, 0.44));

        float diff1 = max(0.0, dot(N, L1));
        float spec1 = pow(max(1e-5, dot(N, H1)), 22.0);
        float broad_sheen = pow(max(1e-5, diff1), 2.2);
        float bounce2 = pow(max(1e-5, dot(N, L2)), 2.8);
        float fresnel = pow(max(1e-5, 1.0 - clamp(N.z, 0.0, 1.0)), 2.5);

        // Internal refracted caustic aurora folds (living captured light inside stone)
        vec2 refr = local * 1.65 - N.xy * 0.28;
        float c_fold1 = 0.5 + 0.5 * sin(refr.x * 2.4 + refr.y * 1.8 + u_time * 0.95);
        float c_fold2 = 0.5 + 0.5 * cos(refr.x * 1.7 - refr.y * 2.5 - u_time * 0.72 + 1.4);
        float caustic = smoothstep(0.25, 0.95, c_fold1 * 0.6 + c_fold2 * 0.4);
        vec3 mood_grad = mix(u_c1, u_c2, clamp(local.x * 0.42 + local.y * 0.42 + 0.52, 0.0, 1.0));
        vec3 caustic_col = mix(u_c1, u_c2, c_fold2);

        float active_mix = clamp(u_up * 0.96 + u_busy * 0.34, 0.0, 1.0);

        // --- DARK VELVET OBSIDIAN GLASS STONE ---
        vec3 dark_core = mix(vec3(0.064, 0.072, 0.094), vec3(0.140, 0.152, 0.188), broad_sheen * 0.72);
        // Subtle atmospheric mood reflection on hover even when idle
        dark_core += mood_grad * (0.045 * u_hover + fresnel * (0.09 + 0.15 * u_hover));
        // Connected: lush subsurface aurora caustics while preserving crisp center text contrast
        vec3 dark_up = mix(vec3(0.052, 0.062, 0.088), mood_grad, 0.20 + (1.0 - dome_z) * 0.28);
        dark_up += caustic_col * caustic * (0.12 + 0.18 * fresnel);
        dark_up += mood_grad * bounce2 * 0.22;
        dark_up += mix(vec3(1.0), u_c1, 0.35) * broad_sheen * 0.12;
        vec3 body_dark = mix(dark_core, dark_up, active_mix);
        // Crisp sculptural glass top-left specular crescent & Fresnel edge glow
        body_dark += vec3(1.0, 0.99, 0.98) * spec1 * mix(0.20, 0.34, active_mix);
        body_dark += mix(vec3(0.85, 0.90, 1.0), u_accent, active_mix) * fresnel * mix(0.16, 0.50, active_mix);

        // --- LIGHT POLISHED WHITE-JADE / PORCELAIN STONE ---
        vec3 light_core = mix(vec3(0.935, 0.922, 0.896), vec3(1.0, 0.998, 0.992), 0.35 + broad_sheen * 0.65);
        light_core = mix(light_core, mix(vec3(1.0), mood_grad, 0.30), fresnel * (0.22 + 0.25 * u_hover));
        // Connected: sunlit opal-porcelain infused with pastel mood radiance (bright core keeps dark text sharp!)
        vec3 opal_tint = mix(vec3(1.0), mood_grad, 0.36);
        vec3 light_up = mix(vec3(0.995, 0.992, 0.985), opal_tint, 0.36 + fresnel * 0.42);
        light_up = mix(light_up, mix(vec3(1.0), caustic_col, 0.45), caustic * 0.24);
        light_up += vec3(1.0) * spec1 * 0.42;
        vec3 body_light = mix(light_core, light_up, active_mix);
        body_light += vec3(1.0) * spec1 * 0.30;
        // Subtle cool-warm porcelain depth shading at bottom rim
        body_light -= vec3(0.05, 0.045, 0.04) * pow(max(1e-5, local.y), 2.2) * (1.0 - active_mix * 0.5);

        vec3 body = mix(body_dark, body_light, u_is_light);

        // Sculpted curved top-left inner glass bevel highlight
        float inner_band = smoothstep(-0.085, -0.008, sdf) * smoothstep(0.008, -0.012, sdf);
        float top_arc = clamp((-local.y * 0.72 - local.x * 0.42) * 0.95 + 0.32, 0.0, 1.0);
        float bot_arc = clamp((local.y * 0.72 + local.x * 0.35) * 0.85 + 0.15, 0.0, 1.0);
        body += vec3(1.0) * inner_band * top_arc * mix(0.28, 0.65, u_is_light);
        body += mood_grad * inner_band * bot_arc * mix(0.18, 0.22, u_is_light) * (0.35 + active_mix * 0.85);

        // Crisp 1.25px precision optical rim border
        float border_mask = smoothstep(px * 1.95, 0.0, abs(sdf));
        vec3 idle_border = mix(vec3(1.0), vec3(0.26, 0.23, 0.20), u_is_light);
        float idle_border_a = mix(0.19, 0.16, u_is_light) + u_hover * 0.16 + top_arc * 0.10;
        vec3 active_border = mix(u_accent, vec3(1.0), top_arc * mix(0.32, 0.20, u_is_light));
        vec3 border_col = mix(idle_border, active_border, clamp(u_up + u_busy, 0.0, 1.0));
        float border_a = mix(idle_border_a, 0.94, clamp(u_up + u_busy, 0.0, 1.0));

        vec3 final_body = mix(body, border_col, border_mask * border_a);
        col.rgb = mix(col.rgb, final_body, body_mask);
        col.a = mix(col.a, 0.985, body_mask);
    }

    out_color = vec4(col.rgb * col.a, col.a);
}
"#;

#[derive(Clone, Copy)]
pub struct SilkUniforms {
    pub res: [f32; 2],
    pub time: f32,
    pub mouse: [f32; 2],
    pub bg: [f32; 3],
    pub c1: [f32; 3],
    pub c2: [f32; 3],
    pub c3: [f32; 3],
    pub intensity: f32,
    pub wave_alpha: f32,
    pub wave_amp: f32,
    pub shift: f32,
    pub is_light: f32,
    pub mote_boost: f32,
    pub mote_col: [f32; 3],
}

#[derive(Clone, Copy)]
pub struct PebbleUniforms {
    pub time: f32,
    pub c1: [f32; 3],
    pub c2: [f32; 3],
    pub accent: [f32; 3],
    pub is_light: f32,
    pub up: f32,
    pub busy: f32,
    pub hover: f32,
    pub scale: f32,
}

struct SilkLocs {
    res: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
    mouse: Option<glow::UniformLocation>,
    bg: Option<glow::UniformLocation>,
    c1: Option<glow::UniformLocation>,
    c2: Option<glow::UniformLocation>,
    c3: Option<glow::UniformLocation>,
    intensity: Option<glow::UniformLocation>,
    wave_alpha: Option<glow::UniformLocation>,
    wave_amp: Option<glow::UniformLocation>,
    shift: Option<glow::UniformLocation>,
    is_light: Option<glow::UniformLocation>,
    mote_boost: Option<glow::UniformLocation>,
    mote_col: Option<glow::UniformLocation>,
}

struct PebbleLocs {
    time: Option<glow::UniformLocation>,
    c1: Option<glow::UniformLocation>,
    c2: Option<glow::UniformLocation>,
    accent: Option<glow::UniformLocation>,
    is_light: Option<glow::UniformLocation>,
    up: Option<glow::UniformLocation>,
    busy: Option<glow::UniformLocation>,
    hover: Option<glow::UniformLocation>,
    scale: Option<glow::UniformLocation>,
}

pub struct GpuShaders {
    silk_prog: glow::Program,
    silk_locs: SilkLocs,
    pebble_prog: glow::Program,
    pebble_locs: PebbleLocs,
    vao: glow::VertexArray,
}

unsafe fn compile_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    let prog = gl.create_program()?;
    let vs = gl.create_shader(glow::VERTEX_SHADER)?;
    gl.shader_source(vs, vert_src);
    gl.compile_shader(vs);
    if !gl.get_shader_compile_status(vs) {
        let log = gl.get_shader_info_log(vs);
        gl.delete_shader(vs);
        gl.delete_program(prog);
        return Err(format!("vertex shader error: {log}"));
    }

    let fs = gl.create_shader(glow::FRAGMENT_SHADER)?;
    gl.shader_source(fs, frag_src);
    gl.compile_shader(fs);
    if !gl.get_shader_compile_status(fs) {
        let log = gl.get_shader_info_log(fs);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        gl.delete_program(prog);
        return Err(format!("fragment shader error: {log}"));
    }

    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    gl.link_program(prog);
    let ok = gl.get_program_link_status(prog);
    let log = gl.get_program_info_log(prog);
    gl.detach_shader(prog, vs);
    gl.detach_shader(prog, fs);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    if !ok {
        gl.delete_program(prog);
        return Err(format!("shader link error: {log}"));
    }
    Ok(prog)
}

impl GpuShaders {
    pub fn new(gl: &glow::Context) -> Result<Arc<Mutex<Self>>, String> {
        let header = if gl.version().is_embedded {
            "#version 300 es\nprecision highp float;\n"
        } else {
            "#version 330 core\n"
        };
        let vert_src = format!("{header}{FULLSCREEN_VERT_BODY}");
        let silk_src = format!("{header}{SILK_FRAG_BODY}");
        let pebble_src = format!("{header}{PEBBLE_FRAG_BODY}");

        unsafe {
            let silk_prog = compile_program(gl, &vert_src, &silk_src)?;
            let pebble_prog = match compile_program(gl, &vert_src, &pebble_src) {
                Ok(p) => p,
                Err(e) => {
                    gl.delete_program(silk_prog);
                    return Err(e);
                }
            };
            let vao = match gl.create_vertex_array() {
                Ok(v) => v,
                Err(e) => {
                    gl.delete_program(silk_prog);
                    gl.delete_program(pebble_prog);
                    return Err(e);
                }
            };
            let silk_locs = SilkLocs {
                res: gl.get_uniform_location(silk_prog, "u_res"),
                time: gl.get_uniform_location(silk_prog, "u_time"),
                mouse: gl.get_uniform_location(silk_prog, "u_mouse"),
                bg: gl.get_uniform_location(silk_prog, "u_bg"),
                c1: gl.get_uniform_location(silk_prog, "u_c1"),
                c2: gl.get_uniform_location(silk_prog, "u_c2"),
                c3: gl.get_uniform_location(silk_prog, "u_c3"),
                intensity: gl.get_uniform_location(silk_prog, "u_intensity"),
                wave_alpha: gl.get_uniform_location(silk_prog, "u_wave_alpha"),
                wave_amp: gl.get_uniform_location(silk_prog, "u_wave_amp"),
                shift: gl.get_uniform_location(silk_prog, "u_shift"),
                is_light: gl.get_uniform_location(silk_prog, "u_is_light"),
                mote_boost: gl.get_uniform_location(silk_prog, "u_mote_boost"),
                mote_col: gl.get_uniform_location(silk_prog, "u_mote_col"),
            };
            let pebble_locs = PebbleLocs {
                time: gl.get_uniform_location(pebble_prog, "u_time"),
                c1: gl.get_uniform_location(pebble_prog, "u_c1"),
                c2: gl.get_uniform_location(pebble_prog, "u_c2"),
                accent: gl.get_uniform_location(pebble_prog, "u_accent"),
                is_light: gl.get_uniform_location(pebble_prog, "u_is_light"),
                up: gl.get_uniform_location(pebble_prog, "u_up"),
                busy: gl.get_uniform_location(pebble_prog, "u_busy"),
                hover: gl.get_uniform_location(pebble_prog, "u_hover"),
                scale: gl.get_uniform_location(pebble_prog, "u_scale"),
            };
            Ok(Arc::new(Mutex::new(Self {
                silk_prog,
                silk_locs,
                pebble_prog,
                pebble_locs,
                vao,
            })))
        }
    }

    pub fn paint_silk(&self, gl: &glow::Context, u: &SilkUniforms) {
        unsafe {
            gl.use_program(Some(self.silk_prog));
            gl.bind_vertex_array(Some(self.vao));
            gl.disable(glow::BLEND);

            let l = &self.silk_locs;
            gl.uniform_2_f32(l.res.as_ref(), u.res[0], u.res[1]);
            gl.uniform_1_f32(l.time.as_ref(), u.time);
            gl.uniform_2_f32(l.mouse.as_ref(), u.mouse[0], u.mouse[1]);
            gl.uniform_3_f32(l.bg.as_ref(), u.bg[0], u.bg[1], u.bg[2]);
            gl.uniform_3_f32(l.c1.as_ref(), u.c1[0], u.c1[1], u.c1[2]);
            gl.uniform_3_f32(l.c2.as_ref(), u.c2[0], u.c2[1], u.c2[2]);
            gl.uniform_3_f32(l.c3.as_ref(), u.c3[0], u.c3[1], u.c3[2]);
            gl.uniform_1_f32(l.intensity.as_ref(), u.intensity);
            gl.uniform_1_f32(l.wave_alpha.as_ref(), u.wave_alpha);
            gl.uniform_1_f32(l.wave_amp.as_ref(), u.wave_amp);
            gl.uniform_1_f32(l.shift.as_ref(), u.shift);
            gl.uniform_1_f32(l.is_light.as_ref(), u.is_light);
            gl.uniform_1_f32(l.mote_boost.as_ref(), u.mote_boost);
            gl.uniform_3_f32(
                l.mote_col.as_ref(),
                u.mote_col[0],
                u.mote_col[1],
                u.mote_col[2],
            );

            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);
            gl.use_program(None);
            gl.enable(glow::BLEND);
        }
    }

    pub fn paint_pebble(&self, gl: &glow::Context, u: &PebbleUniforms) {
        unsafe {
            gl.use_program(Some(self.pebble_prog));
            gl.bind_vertex_array(Some(self.vao));
            gl.enable(glow::BLEND);
            gl.blend_func_separate(
                glow::ONE,
                glow::ONE_MINUS_SRC_ALPHA,
                glow::ONE_MINUS_DST_ALPHA,
                glow::ONE,
            );

            let l = &self.pebble_locs;
            gl.uniform_1_f32(l.time.as_ref(), u.time);
            gl.uniform_3_f32(l.c1.as_ref(), u.c1[0], u.c1[1], u.c1[2]);
            gl.uniform_3_f32(l.c2.as_ref(), u.c2[0], u.c2[1], u.c2[2]);
            gl.uniform_3_f32(l.accent.as_ref(), u.accent[0], u.accent[1], u.accent[2]);
            gl.uniform_1_f32(l.is_light.as_ref(), u.is_light);
            gl.uniform_1_f32(l.up.as_ref(), u.up);
            gl.uniform_1_f32(l.busy.as_ref(), u.busy);
            gl.uniform_1_f32(l.hover.as_ref(), u.hover);
            gl.uniform_1_f32(l.scale.as_ref(), u.scale);

            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    }

    pub fn destroy(&self, gl: &glow::Context) {
        unsafe {
            gl.delete_program(self.silk_prog);
            gl.delete_program(self.pebble_prog);
            gl.delete_vertex_array(self.vao);
        }
    }
}
