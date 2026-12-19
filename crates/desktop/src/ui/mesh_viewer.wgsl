struct Camera {
    rotation: vec4f,
    transform: vec4f,
}
@group(0) @binding(0) var<uniform> camera: Camera;

struct Vertex {
    @builtin(position) clip: vec4f,
    @location(0) position: vec3f,
}

@vertex
fn vs(@location(0) vertex: vec3f) -> Vertex {
    let q = camera.rotation;
    let point = vertex + 2.0 * cross(q.xyz, cross(q.xyz, vertex) + q.w * vertex);
    let xy = point.xy * camera.transform.xy + camera.transform.zw;
    return Vertex(vec4f(xy, 0.5 - point.z * 0.45, 1.0), point);
}

@fragment
fn fs(in: Vertex) -> @location(0) vec4f {
    let n = normalize(cross(dpdy(in.position), dpdx(in.position)));
    let light = normalize(vec3f(-0.4, 0.65, 0.8));
    let diffuse = max(dot(n, light), 0.0);
    let halfway = normalize(light + vec3f(0., 0., 1.));
    let gloss = pow(max(dot(n, halfway), 0.), 32.);
    let color = vec3f(0.38, 0.77, 0.85) * (0.38 + 0.62 * diffuse);
    return vec4f(color + vec3f(0.19 * gloss), 1.);
}
