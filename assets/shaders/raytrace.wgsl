#import bevy_render::view::View
#import bevy_render::globals::Globals

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> globals: Globals;
@group(0) @binding(2) var out_color: texture_storage_2d<rgba16float, write>;
@group(0) @binding(3) var out_depth: texture_storage_2d<r32float, write>;

struct Ray {
    origin: vec3<f32>,
    dir: vec3<f32>,
    inv_dir: vec3<f32>,
}

struct RayHit {
    hit: bool,
    t1: f32,
    t2: f32,
    aabb: Aabb,
}

struct Aabb {
    min: vec3<f32>,
    max: vec3<f32>,
}

@compute @workgroup_size(8, 8, 1)
fn raytrace(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(out_color);
    if any(id.xy >= size) {
        return;
    }

    let ray = camera_ray(id.xy, size);

    let color = vec3(f32(ray_aabb(ray, Aabb(vec3(-0.5, -0.5, 5.0), vec3(0.5, 0.5, 6.0))).hit));
    let depth = 0.0;

    textureStore(out_color, id.xy, vec4(color, 1.0));
    textureStore(out_depth, id.xy, vec4(depth, 0.0, 0.0, 0.0));
}

fn ray_aabb(ray: Ray, aabb: Aabb) -> RayHit {
    let t1 = (aabb.min - ray.origin) * ray.inv_dir;
    let t2 = (aabb.max - ray.origin) * ray.inv_dir;
    let tmin = min(t1, t2);
    let tmax = max(t1, t2);
    let t_near = max(max(tmin.x, tmin.y), tmin.z);
    let t_far = min(min(tmax.x, tmax.y), tmax.z);
    let hit = t_far >= max(t_near, 0.0);
    return RayHit(hit, t_near, t_far, aabb);
}

fn camera_ray(pixel: vec2<u32>, size: vec2<u32>) -> Ray {
    let uv = (vec2<f32>(pixel) + 0.5) / vec2<f32>(size);
    let ndc = vec2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = view.world_from_clip * vec4(ndc, 1.0, 1.0);
    let far = view.world_from_clip * vec4(ndc, 0.5, 1.0);
    let origin = near.xyz / near.w;
    let dir = normalize(far.xyz / far.w - origin);
    return Ray(origin, dir, 1.0 / dir);
}

fn ndc_depth(world_position: vec3<f32>) -> f32 {
    let clip = view.clip_from_world * vec4(world_position, 1.0);
    return clip.z / clip.w;
}
