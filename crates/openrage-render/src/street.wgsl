// Light-space depth and street materials. No traffic cameras were harmed.
@group(1) @binding(0) var sun_depth: texture_depth_2d;
@group(1) @binding(1) var sun_sampler: sampler_comparison;

@vertex
fn vs_depth(@location(0) p: vec3<f32>) -> @builtin(position) vec4<f32> {
    return u.sun * vec4<f32>(p, 1.);
}

fn visibility(p:vec3<f32>, n:vec3<f32>) -> f32 {
    let s = (u.sun * vec4<f32>(p + n * 0.018,1.)).xyz;
    let at = vec2<f32>(0.5 + 0.5*s.x, 0.5 - 0.5*s.y);
    let edge = max(abs(s.x),abs(s.y));
    if edge >= 1. || s.z <= 0. || s.z >= 1. { return 1.; }
    var sum = 0.;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let offset = vec2<f32>(f32(x),f32(y)) / 2048.;
            sum += textureSampleCompareLevel(sun_depth,sun_sampler,at + offset,s.z - 0.00005);
        }
    }
    return mix(sum / 9.,1.,smoothstep(0.88,1.,edge));
}

fn grain(coord:vec2<f32>) -> f32 {
    let a = fract(vec3<f32>(floor(coord).xyx)*vec3<f32>(0.1031,0.119,0.0973));
    let b = a + dot(a,a.yzx+31.7);
    return fract((b.x+b.y)*b.z)-0.5;
}

@fragment
fn fs_street(i:VsOut) -> @location(0) vec4<f32> {
    let n = normalize(i.normal);
    let light = normalize(-u.light_dir.xyz);
    let view = normalize(u.eye.xyz-i.world);
    let shade = visibility(i.world,n);
    let direct = max(dot(light,n),0.) * shade;
    let sky = vec3<f32>(0.21,0.272,0.367) * (0.85+0.23*n.z);
    var base = i.color.rgb;
    let kind = i.uv.x;
    if kind > 1.5 {
        let amt = select(0.18,0.36,kind>2.5);
        base *= 1. + amt * (grain(i.world.xy*10.)+0.45*grain(i.world.xy*2.));
    }
    var color = base*(sky + vec3<f32>(1.12,1.01,0.88)*direct);
    if abs(kind-1.)<0.1 {
        let reflected = reflect(-view,n);
        let fresnel = pow(1.-clamp(dot(view,n),0.,1.),3.);
        let horizon = smoothstep(-0.15,0.6,reflected.z);
        let env = mix(vec3<f32>(0.065,0.115,0.129), vec3<f32>(0.42,0.69,0.94),horizon);
        color = mix(color,env,(0.22+0.52*fresnel)*(0.68+0.32*shade));
        color += vec3<f32>(pow(max(dot(reflected,light),0.),50.)*shade);
    }
    if max(max(base.r,base.g),base.b)>1.5 {color=max(color,base*0.85);}
    let haze = smoothstep(22.,95.,distance(u.eye.xyz,i.world));
    return vec4<f32>(mix(color,vec3<f32>(0.52,0.67,0.8),haze*0.52),1.);
}
