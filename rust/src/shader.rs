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

    vec2 center = vec2((u_mouse.x - 0.5) * 0.08 * aspect, -0.09 + (u_mouse.y - 0.42) * 0.08);

    // Three richly separated drifting Solstice silk orbs (c1 primary, c2 warm contrast, c3 soft mist)
    vec2 o0 = center + vec2(cos(u_time + u_shift) * 0.22 * aspect, sin(u_time * 0.85) * 0.14);
    vec2 o1 = center + vec2(cos(u_time * 0.72 + 2.35) * 0.26 * aspect, sin(u_time * 0.78 + 1.15) * 0.16);
    vec2 o2 = center + vec2(sin(u_time * 1.04 + 4.2) * 0.19 * aspect, cos(u_time * 0.62) * 0.15);

    float d0 = length(p - o0) / (0.44 * aspect);
    float d1 = length(p - o1) / (0.38 * aspect);
    float d2 = length(p - o2) / (0.34 * aspect);

    float g0 = exp(-d0 * d0 * 2.85);
    float g1 = exp(-d1 * d1 * 2.95);
    float g2 = exp(-d2 * d2 * 3.10);

    vec3 col = u_bg;

    // Dark Velvet Dusk: soft luminous screen-blend with crisp chromatic depth
    vec3 aura_dark = (u_c1 * g0 * 1.05 + u_c2 * g1 * 0.95 + u_c3 * g2 * 0.80) * u_intensity * 1.25;
    vec3 col_dark = 1.0 - (1.0 - col) * (1.0 - clamp(aura_dark, 0.0, 0.88));

    // Light Morning Porcelain: airy warm silk wash
    float w0 = clamp(g0 * u_intensity * 0.82, 0.0, 0.36);
    float w1 = clamp(g1 * u_intensity * 0.74, 0.0, 0.32);
    float w2 = clamp(g2 * u_intensity * 0.68, 0.0, 0.28);
    vec3 col_light = mix(col, u_c1, w0);
    col_light = mix(col_light, u_c2, w1);
    col_light = mix(col_light, u_c3, w2);

    col = mix(col_dark, col_light, u_is_light);

    // Dual living speed-reactive silk light ribbons when connecting/connected
    if (u_wave_alpha > 0.002) {
        float env = sin(clamp(uv.x, 0.0, 1.0) * 3.14159265);
        for (int k = 0; k < 2; k++) {
            float fk = float(k);
            float base_y = 0.40 + fk * 0.065;
            float wave_y = base_y + sin(uv.x * 3.9 + u_time * 1.35 + fk * 1.65) * u_wave_amp * env;
            float dist_px = abs(uv.y - wave_y) * u_res.y;
            float core = exp(-dist_px * 0.72);
            float halo = exp(-dist_px * 0.16) * 0.24;
            vec3 wcol = (k == 0) ? u_c1 : u_c2;
            float alpha = (core + halo) * u_wave_alpha;
            col = mix(col, wcol, clamp(alpha, 0.0, 0.72));
        }
    }

    // Soft twinkling atmospheric light motes
    if (u_mote_boost > 0.01) {
        float mote_sum = 0.0;
        for (int i = 0; i < 24; i++) {
            float fi = float(i);
            float seed_x = hash21(vec2(fi * 1.17, 3.71));
            float seed_y = hash21(vec2(fi * 2.31, 7.13));
            float vx = (hash21(vec2(fi, 11.4)) - 0.5) * 0.018;
            float vy = -0.015 - hash21(vec2(fi, 19.8)) * 0.022;
            vec2 mp = vec2(fract(seed_x + u_time * vx), fract(seed_y + u_time * vy));
            vec2 diff = (uv - mp) * u_res;
            float r = 1.1 + hash21(vec2(fi, 29.2)) * 1.4;
            float d = length(diff);
            float twinkle = 0.50 + 0.50 * sin(u_time * 2.1 + fi * 1.9);
            mote_sum += smoothstep(r + 1.0, 0.0, d) * twinkle;
        }
        col = mix(col, u_mote_col, clamp(mote_sum * u_mote_boost * 0.50, 0.0, 0.62));
    }

    // Sub-LSB filmic dither to eliminate 8-bit gradient banding
    float dither = (hash21(gl_FragCoord.xy + fract(u_time)) - 0.5) / 255.0;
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
    float px = 2.0 / 280.0;
    float r_len = length(p);
    float ang = atan(p.y, p.x);

    // Edge fade so radial bloom/ripples vanish cleanly before box boundary (zero square clipping!)
    float edge_fade = smoothstep(1.0, 0.80, max(abs(p.x), abs(p.y)));

    // Subtle, graceful organic river-stone morphing (matches Solstice CSS 46%/54% curves!)
    float morph_amp = mix(0.011, 0.018, max(u_up, u_busy));
    float speed = mix(0.75, 1.35, u_up) + u_busy * 2.1;
    float deform =
        cos(2.0 * ang + u_time * speed) * morph_amp +
        sin(3.0 * ang - u_time * speed * 0.72) * (morph_amp * 0.45);

    float base_r = 0.545 * u_scale;
    float blob_r = base_r + deform * u_scale;
    float sdf = r_len - blob_r;

    vec4 col = vec4(0.0);

    // 1. Soft ground shadow (offset slightly down) + mood-tinted ambient bloom when up/busy
    vec2 sp = p - vec2(0.0, 0.055);
    float shadow_d = max(0.0, length(sp) - blob_r * 0.96);
    float shadow_a = exp(-shadow_d * 8.5) * mix(0.34, 0.11, u_is_light) * (1.0 - u_up * 0.55) * edge_fade;
    col = vec4(vec3(0.0), shadow_a);

    float bloom_str = mix(0.06, 0.42, u_up) + u_busy * 0.24 + u_hover * 0.08;
    float bloom = exp(-max(0.0, sdf) * 6.5) * bloom_str * edge_fade;
    vec3 bloom_tint = mix(u_c1, u_c2, 0.35 + 0.35 * sin(ang + u_time * 0.7));
    float ba = clamp(bloom * mix(1.0, 0.55, u_is_light), 0.0, 0.85);
    col.rgb = mix(col.rgb, bloom_tint, clamp(ba / max(0.001, col.a + ba), 0.0, 1.0));
    col.a = clamp(col.a + ba * (1.0 - col.a), 0.0, 1.0);

    // 2. Three concentric expanding silk ripple rings when connected
    if (u_up > 0.01) {
        for (int i = 0; i < 3; i++) {
            float phase = fract(u_time * 0.27 + float(i) / 3.0);
            float rr = mix(base_r * 0.96, 0.93, 1.0 - pow(1.0 - phase, 2.2));
            float ring = exp(-abs(r_len - rr) / (px * 1.4));
            float fade = (1.0 - phase) * (1.0 - phase) * 0.50 * u_up * edge_fade;
            vec3 rcol = (i == 1) ? u_c2 : u_accent;
            float ra = ring * fade;
            col.rgb = mix(col.rgb, rcol, clamp(ra, 0.0, 1.0));
            col.a = clamp(col.a + ra, 0.0, 1.0);
        }
    }

    // 3. Luminous orbital comet arc when connecting (busy) or subtle rim glint when connected
    float orbit_vis = u_up * 0.45 + u_busy * 0.95;
    if (orbit_vis > 0.01) {
        float orbit_r = blob_r + 0.042 * u_scale;
        float orbit_d = abs(r_len - orbit_r);
        float orbit_w = px * mix(1.4, 2.3, u_busy);
        float orbit_mask = smoothstep(orbit_w * 2.0, 0.0, orbit_d);
        float orbit_speed = mix(0.8, 4.6, u_busy);
        float rel_ang = fract((ang - u_time * orbit_speed) / 6.2831853);
        float tail = pow(rel_ang, mix(2.0, 4.2, u_busy));
        float head = smoothstep(0.95, 1.0, rel_ang) * 0.55;
        vec3 orbit_col = mix(u_c1, u_c2, rel_ang);
        float oa = orbit_mask * (tail + head) * clamp(orbit_vis, 0.0, 1.0) * edge_fade;
        col.rgb = mix(col.rgb, orbit_col, clamp(oa, 0.0, 1.0));
        col.a = clamp(col.a + oa, 0.0, 1.0);
    }

    // 4. Inner velvety glass-porcelain body
    float body_mask = smoothstep(px * 1.25, -px * 1.25, sdf);
    if (body_mask > 0.001) {
        vec2 local = p / max(0.001, base_r);
        float spot = exp(-dot(local - vec2(-0.34, -0.36), local - vec2(-0.34, -0.36)) * 1.65);

        // Dark Velvet Dusk body (matches radial-gradient(circle at 32% 28%, rgba(255,255,255,0.09), rgba(22,24,30,0.92)))
        vec3 dark_idle = mix(vec3(0.086, 0.094, 0.120), vec3(0.155, 0.165, 0.200), spot * 0.75);
        vec3 dark_tint = mix(u_c1, u_c2, clamp(local.x * 0.45 + local.y * 0.45 + 0.5, 0.0, 1.0));
        vec3 dark_up = mix(vec3(0.062, 0.072, 0.096), dark_tint, 0.26 + spot * 0.22) + vec3(0.18) * spot * 0.65;
        vec3 body_dark = mix(dark_idle, dark_up, u_up * 0.95 + u_busy * 0.28);

        // Light Morning Porcelain body (matches radial-gradient(circle at 32% 28%, #ffffff, #eae6de))
        vec3 light_idle = mix(vec3(0.925, 0.910, 0.880), vec3(1.0, 1.0, 1.0), spot * 0.92);
        vec3 light_tint = mix(u_c1, u_c2, clamp(local.x * 0.45 + local.y * 0.45 + 0.5, 0.0, 1.0));
        vec3 light_up = mix(vec3(1.0), light_tint, 0.24 * (1.0 - spot * 0.55));
        vec3 body_light = mix(light_idle, light_up, u_up * 0.95 + u_busy * 0.22);

        vec3 body = mix(body_dark, body_light, u_is_light);

        // Soft inner top-left specular bevel
        float inner_rim = smoothstep(-0.07, 0.0, sdf) * smoothstep(0.01, -0.01, sdf);
        float top_spec = clamp((-local.y * 0.65 - local.x * 0.35) * 0.7 + 0.35, 0.0, 1.0);
        body += vec3(1.0) * inner_rim * top_spec * mix(0.20, 0.45, u_is_light);

        // Crisp 1.2px outer border
        float border_mask = smoothstep(px * 1.9, 0.0, abs(sdf));
        vec3 idle_border = mix(vec3(1.0), vec3(0.22, 0.20, 0.18), u_is_light);
        float idle_border_a = mix(0.16, 0.14, u_is_light) + u_hover * 0.12;
        vec3 border_col = mix(idle_border, u_accent, clamp(u_up + u_busy, 0.0, 1.0));
        float border_a = mix(idle_border_a, 0.94, clamp(u_up + u_busy, 0.0, 1.0));

        vec3 final_body = mix(body, border_col, border_mask * border_a);
        col.rgb = mix(col.rgb, final_body, body_mask);
        col.a = mix(col.a, 0.97, body_mask);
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
            let pebble_prog = compile_program(gl, &vert_src, &pebble_src)?;
            let vao = gl.create_vertex_array()?;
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
        }
    }

    pub fn paint_pebble(&self, gl: &glow::Context, u: &PebbleUniforms) {
        unsafe {
            gl.use_program(Some(self.pebble_prog));
            gl.bind_vertex_array(Some(self.vao));
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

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
