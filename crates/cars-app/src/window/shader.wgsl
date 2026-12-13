// SPDX-License-Identifier: GPL-3.0-only
// Derived from ChairPlay (io/github/numberonebot/chairplay/media/PictureGl.kt).

const MODE_I420: u32 = 0u;
const MODE_NV12: u32 = 1u;
const MODE_RGBA: u32 = 2u;

struct Params {
    mode: u32,
    srgb_target: u32,
    padding: vec2<u32>,
    color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var plane0: texture_2d<f32>;
@group(0) @binding(2) var plane1: texture_2d<f32>;
@group(0) @binding(3) var plane2: texture_2d<f32>;
@group(0) @binding(4) var picture_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VertexOut {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    var out: VertexOut;
    out.uv = vec2<f32>(corner.x, 1.0 - corner.y);
    out.position = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

// BT.709, limited (studio) range: Y 16..235, Cb/Cr 16..240.
fn bt709_limited(y: f32, u: f32, v: f32) -> vec3<f32> {
    let luma = (y - 16.0 / 255.0) * (255.0 / 219.0);
    let cb = (u - 128.0 / 255.0) * (255.0 / 224.0);
    let cr = (v - 128.0 / 255.0) * (255.0 / 224.0);
    return vec3<f32>(luma + 1.5748 * cr, luma - 0.1873 * cb - 0.4681 * cr, luma + 1.8556 * cb);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let s0 = textureSample(plane0, picture_sampler, in.uv);
    let s1 = textureSample(plane1, picture_sampler, in.uv);
    let s2 = textureSample(plane2, picture_sampler, in.uv);
    var rgb: vec3<f32>;
    switch params.mode {
        case MODE_I420: {
            rgb = bt709_limited(s0.r, s1.r, s2.r);
        }
        case MODE_NV12: {
            rgb = bt709_limited(s0.r, s1.r, s1.g);
        }
        case MODE_RGBA: {
            rgb = s0.rgb;
        }
        default: {
            rgb = params.color.rgb;
        }
    }
    rgb = clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    if params.srgb_target != 0u {
        rgb = srgb_to_linear(rgb);
    }
    return vec4<f32>(rgb, 1.0);
}
