#![allow(dead_code)]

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

void main() {
    vec2 uv = vec2(v_uv.x, 1.0 - v_uv.y);
    float aspect = u_res.x / max(1.0, u_res.y);
    vec2 p = vec2((uv.x - 0.5) * aspect, uv.y - 0.5);

    // Subtle mouse-tracked atmospheric focal center (matches Electron Solstice canvas)
    vec2 mouse_off = vec2((u_mouse.x - 0.5) * 0.07 * aspect, (u_mouse.y - 0.42) * 0.07);
    vec2 center = vec2(0.0, -0.11) + mouse_off;

    // 1. Three soft drifting Solstice radial silk orbs (matches Electron makeOrbSprite falloff)
    vec2 o0 = center + vec2(cos(u_time + u_shift) * 0.14 * aspect, sin(u_time * 0.9) * 0.10);
    vec2 o1 = center + vec2(cos(u_time * 0.7 + 2.2) * 0.18 * aspect, sin(u_time * 0.8 + 1.1) * 0.12);
    vec2 o2 = center + vec2(sin(u_time * 1.1 + 4.1) * 0.12 * aspect, cos(u_time * 0.6) * 0.11);

    float d0 = length(p - o0) / max(1e-4, 0.44 * aspect);
    float d1 = length(p - o1) / max(1e-4, 0.38 * aspect);
    float d2 = length(p - o2) / max(1e-4, 0.34 * aspect);

    float g0 = exp(-d0 * d0 * 2.8) * (1.0 - smoothstep(0.25, 1.35, d0));
    float g1 = exp(-d1 * d1 * 2.8) * (1.0 - smoothstep(0.25, 1.35, d1));
    float g2 = exp(-d2 * d2 * 2.8) * (1.0 - smoothstep(0.25, 1.35, d2));

    // Whisper-subtle edge vignette to keep corners grounded velvet
    float vig_d = length(vec2((uv.x - 0.5) * 1.08, (uv.y - 0.48) * 1.14));
    float vig = smoothstep(0.28, 1.15, vig_d);

    // --- DARK VELVET DUSK (#0b0c10) ---
    // Calm deep obsidian canvas with restrained additive/screen mood bloom
    vec3 dark_base = u_bg * (1.0 - vig * 0.16);
    vec3 aura_dark = (u_c1 * g0 + u_c2 * g1 + u_c3 * g2) * u_intensity * 0.78;
    vec3 col_dark = 1.0 - (1.0 - dark_base) * (1.0 - clamp(aura_dark, 0.0, 0.62));

    // --- LIGHT MORNING PORCELAIN (#f6f4ef) ---
    // Warm matte porcelain canvas with soft source-over watercolor mood orbs
    vec3 col_light = u_bg * (1.0 - vig * 0.025);
    float lw0 = clamp(g0 * u_intensity * 0.82, 0.0, 0.34);
    float lw1 = clamp(g1 * u_intensity * 0.78, 0.0, 0.32);
    float lw2 = clamp(g2 * u_intensity * 0.72, 0.0, 0.28);
    col_light = mix(col_light, u_c1, lw0);
    col_light = mix(col_light, u_c2, lw1);
    col_light = mix(col_light, u_c3, lw2);

    vec3 col = mix(col_dark, col_light, u_is_light);

    // 2. Delicate silk ribbons — ONLY visible when connected or busy (zero idle clutter)
    if (u_wave_alpha >= 0.005) {
        float env = sin(clamp(uv.x, 0.0, 1.0) * 3.14159265);
        float amp = max(0.015, u_wave_amp * 0.80);
        for (int k = 0; k < 2; k++) {
            float fk = float(k);
            float base_y = 0.41 + fk * 0.06;
            float phase = u_time * 1.35 + fk * 1.6;
            float wave_y = base_y + sin(uv.x * 3.8 + phase) * amp * env;

            float dist_px = abs(uv.y - wave_y) * u_res.y;
            float core = exp(-dist_px * 1.25);
            float halo = exp(-dist_px * 0.28) * 0.14;
            vec3 wcol = (k == 0) ? u_c1 : u_c2;
            float alpha = (core + halo) * u_wave_alpha * env;

            if (u_is_light < 0.5) {
                col = 1.0 - (1.0 - col) * (1.0 - clamp(wcol * alpha * 0.92, 0.0, 0.42));
            } else {
                vec3 light_wcol = mix(wcol, u_mote_col, 0.30);
                col = mix(col, light_wcol, clamp(alpha * 0.88, 0.0, 0.42));
            }
        }
    }

    // 3. Soft, subtle atmospheric drifting motes (low opacity, never distracting)
    if (u_mote_boost > 0.01) {
        float mote_acc = 0.0;
        for (int i = 0; i < 22; i++) {
            float fi = float(i);
            bool bright = (i >= 14);
            float seed_x = hash21(vec2(fi * 1.17, 3.71));
            float seed_y = hash21(vec2(fi * 2.31, 7.13));
            float vx = (hash21(vec2(fi, 11.4)) - 0.5) * 0.012;
            float vy = -0.008 - hash21(vec2(fi, 19.8)) * 0.012;
            vec2 mp = vec2(
                fract(seed_x + u_time * vx),
                fract(seed_y + u_time * vy)
            );
            float d = length((uv - mp) * u_res);
            float r = 0.85 + hash21(vec2(fi, 29.2)) * 1.15;
            float twinkle = 0.55 + 0.45 * sin(u_time * (1.2 + hash21(vec2(fi, 41.2))) + fi * 2.1);
            float w = bright ? 0.56 : 0.28;
            mote_acc += (1.0 - smoothstep(0.0, r + 0.85, d)) * w * twinkle;
        }
        col = mix(col, u_mote_col, clamp(mote_acc * u_mote_boost * 0.42, 0.0, 0.34));
    }

    // 4. Triangular-PDF dither to prevent 8-bit dark gradient banding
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

    // Airtight radial + box edge fade so outer shadow, aura & ripples NEVER clip at quad edges
    float box_fade = 1.0 - smoothstep(0.78, 0.99, max(abs(p.x), abs(p.y)));
    float rad_fade = 1.0 - smoothstep(0.74, 0.99, r_len);
    float edge_fade = box_fade * rad_fade;

    // Calm organic river-stone breathing & subtle silhouette asymmetry (matches Electron .pebble-btn)
    float breath_speed = mix(0.96, 1.32, u_up) + u_busy * 3.3;
    float breath_amp = mix(0.006, 0.011, max(u_up, u_busy)) + u_busy * 0.012;
    float breath = 1.0 + sin(u_time * breath_speed) * breath_amp;

    float morph_amp = mix(0.008, 0.013, max(u_up, u_busy));
    float morph_speed = mix(0.55, 0.95, u_up) + u_busy * 1.8;
    float deform =
        cos(2.0 * ang + u_time * morph_speed) * morph_amp +
        sin(3.0 * ang - u_time * morph_speed * 0.68) * (morph_amp * 0.42);

    float sc = u_scale * breath;
    float base_r = 0.543 * sc;
    float blob_r = base_r + deform * sc;
    float sdf = r_len - blob_r;

    vec4 col = vec4(0.0);

    // 1. Soft grounded drop shadow (deep velvet in Dark, warm porcelain shadow in Light)
    vec2 sp = p - vec2(0.0, 0.064);
    float d_sh = max(0.0, length(sp) - blob_r * 0.94);
    float sh_a = exp(-d_sh * 7.2) * mix(0.36, 0.10, u_is_light) * (1.0 - u_up * 0.48) * edge_fade;
    vec3 sh_col = mix(vec3(0.0, 0.0, 0.0), vec3(0.118, 0.094, 0.071), u_is_light);
    col = vec4(sh_col, clamp(sh_a, 0.0, 0.44));

    // 2. Subtle tasteful ambient aura (zero blinding glare; matches Electron --accent-glow)
    float bloom_str = u_up * 0.24 + u_busy * 0.14 + u_hover * 0.05;
    if (bloom_str > 0.002) {
        float d_aura = max(0.0, length(p - vec2(0.0, 0.036)) - blob_r * 0.96);
        float bloom = exp(-d_aura * 6.0) * bloom_str * edge_fade;
        vec3 bloom_tint = mix(u_accent, u_c1, 0.35);
        float ba = clamp(bloom * mix(0.95, 0.72, u_is_light), 0.0, 0.32);
        col.rgb = mix(col.rgb, bloom_tint, clamp(ba / max(0.001, col.a + ba), 0.0, 1.0));
        col.a = clamp(col.a + ba * (1.0 - col.a), 0.0, 1.0);
    }

    // 3. Three gentle thin 1px silk ripples when connected (alpha <= 0.38)
    if (u_up > 0.01) {
        for (int i = 0; i < 3; i++) {
            float phase = fract(u_time * 0.278 + float(i) / 3.0);
            float ease = 1.0 - pow(max(1e-5, 1.0 - phase), 2.5);
            float rr = mix(base_r * 0.96, 0.93, ease);
            float ring = exp(-abs(r_len - rr) / (px * 1.05));
            float fade = pow(max(1e-5, 1.0 - phase), 1.6)
                       * smoothstep(0.0, 0.06, phase)
                       * 0.36 * u_up * edge_fade;
            vec3 rcol = (i == 1) ? u_c2 : u_accent;
            float ra = clamp(ring * fade, 0.0, 0.38);
            col.rgb = mix(col.rgb, rcol, ra);
            col.a = clamp(col.a + ra * (1.0 - col.a), 0.0, 1.0);
        }
    }

    // 4. Whisper-subtle rotating orbital glint (idle ~0.22, connected ~0.62) & smooth busy spinner arc
    float orbit_vis = max(mix(0.22 + u_hover * 0.12, 0.62, u_up), u_busy * 0.90);
    if (orbit_vis > 0.005) {
        float orbit_r = blob_r + 0.042 * sc + cos(2.0 * ang - u_time * 0.45) * 0.007 * sc;
        float orbit_d = abs(r_len - orbit_r);
        float orbit_w = px * mix(1.30, 1.90, u_busy);
        float orbit_ring = 1.0 - smoothstep(orbit_w * 0.25, orbit_w * 1.45, orbit_d);

        float rot_speed = mix(0.45, 0.84, u_up) + u_busy * 4.8;
        float rel = fract((ang - u_time * rot_speed) / 6.2831853);
        float idle_arc = smoothstep(0.0, 0.16, rel) * (1.0 - smoothstep(0.36, 0.62, rel));
        float busy_arc = pow(max(1e-5, rel), 3.2) * (1.0 - smoothstep(0.96, 1.0, rel));
        float arc = mix(idle_arc, busy_arc, u_busy);

        vec3 ocol = mix(u_c1, u_c2, clamp(rel * 1.8, 0.0, 1.0));
        float oa = clamp(orbit_ring * arc * orbit_vis * edge_fade, 0.0, 0.90);
        col.rgb = mix(col.rgb, ocol, oa);
        col.a = clamp(col.a + oa * (1.0 - col.a), 0.0, 1.0);
    }

    // 5. Matte-Velvet / Ceramic River-Stone Body (true Electron .pebble-btn parity, zero plastic glare)
    float body_mask = 1.0 - smoothstep(-px * 1.15, px * 1.15, sdf);
    if (body_mask > 0.001) {
        vec2 local = p / max(1e-4, blob_r);
        // Radial focal point at (32%, 28%) matching CSS radial-gradient(circle at 32% 28%, ...)
        float gdist = clamp(length(local - vec2(-0.36, -0.44)) * 0.66, 0.0, 1.0);
        float active_mix = clamp(u_up + u_busy * 0.25, 0.0, 1.0);

        // --- DARK VELVET OBSIDIAN STONE ---
        // Idle: calm velvety stone #22252e (top-left gentle lift) -> #13151b (deep obsidian core)
        vec3 dark_idle = mix(
            vec3(0.133, 0.145, 0.180),
            vec3(0.075, 0.082, 0.106),
            smoothstep(0.0, 1.0, gdist)
        );
        dark_idle += vec3(0.012, 0.013, 0.016) * u_hover;

        // Connected: calm organic blend of c1 (~18-24%) & c2 (~14-18%) into deep obsidian #0f1116
        vec3 obsidian = vec3(0.059, 0.067, 0.086);
        float w_lift = exp(-gdist * gdist * 4.5);
        float w_c1   = smoothstep(0.05, 0.46, gdist) * (1.0 - smoothstep(0.48, 0.95, gdist));
        float w_c2   = smoothstep(0.40, 0.78, gdist) * (1.0 - smoothstep(0.76, 1.05, gdist));
        vec3 dark_up = obsidian;
        dark_up = mix(dark_up, u_c1, 0.09 + 0.13 * (1.0 - gdist) + 0.06 * w_c1);
        dark_up = mix(dark_up, u_c2, 0.14 * w_c2 + 0.04 * gdist);
        dark_up += vec3(1.0) * w_lift * 0.06;

        vec3 body_dark = mix(dark_idle, dark_up, active_mix);

        // --- LIGHT MORNING PORCELAIN CERAMIC STONE ---
        // Idle: soft matte porcelain #ffffff -> #ece8e0
        vec3 light_idle = mix(
            vec3(1.0, 1.0, 1.0),
            vec3(0.925, 0.910, 0.878),
            smoothstep(0.0, 1.0, gdist)
        );
        // Connected: subtle pastel mood wash on crisp porcelain (preserves dark text legibility)
        vec3 lc1 = mix(vec3(1.0), u_c1, 0.24);
        vec3 lc2 = mix(vec3(1.0), u_c2, 0.22);
        vec3 light_up = mix(vec3(1.0), lc1, smoothstep(0.0, 0.56, gdist));
        light_up = mix(light_up, lc2, smoothstep(0.46, 1.0, gdist));

        vec3 body_light = mix(light_idle, light_up, active_mix);

        vec3 body = mix(body_dark, body_light, u_is_light);

        // Whisper-subtle 1px top inset highlight (matches CSS inset 0 1px 2px)
        float inset_rim = smoothstep(-px * 2.8, -px * 0.8, sdf) * (1.0 - smoothstep(-px * 0.8, 0.0, sdf));
        float top_w = clamp(-local.y * 0.85 - local.x * 0.25, 0.0, 1.0);
        body += vec3(1.0) * inset_rim * top_w * mix(mix(0.11, 0.17, active_mix), 0.52, u_is_light);

        // Crisp 1px stone border (rgba(255,255,255,0.15) dark idle, rgba(28,25,22,0.16) light idle, u_accent active)
        float border_mask = 1.0 - smoothstep(0.0, px * 1.45, abs(sdf));
        vec3 idle_bd = mix(vec3(1.0), vec3(0.110, 0.098, 0.086), u_is_light);
        float idle_bd_a = mix(0.15, 0.16, u_is_light) + u_hover * 0.08;
        float state_act = clamp(u_up + u_busy, 0.0, 1.0);
        vec3 border_col = mix(idle_bd, u_accent, state_act);
        float border_a = mix(idle_bd_a, 0.88, state_act);

        vec3 final_body = mix(body, border_col, border_mask * border_a);
        col.rgb = mix(col.rgb, final_body, body_mask);
        col.a = mix(col.a, 0.96, body_mask);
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
