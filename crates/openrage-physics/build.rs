// Summoning a C++ compiler requires a circle of correctly placed flags.
use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../vendor/bullet3");
    println!("cargo:rerun-if-changed=native/bullet_bridge.cpp");
    println!("cargo:rerun-if-changed=native/CMakeLists.txt");
    if env::var_os("CARGO_FEATURE_BULLET_BACKEND").is_none() {
        return;
    }

    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let bullet = manifest.join("../../vendor/bullet3");
    if !bullet.join("CMakeLists.txt").is_file() {
        panic!("Bullet submodule is unavailable; run `git submodule update --init --recursive`");
    }
    let build = PathBuf::from(env::var_os("OUT_DIR").expect("out dir")).join("bullet-build");
    let bullet_arg = format!("-DBULLET3_DIR={}", bullet.display());
    let cmake = Command::new("cmake")
        .current_dir(&manifest)
        .args([
            "-S",
            "native",
            "-B",
            build.to_str().expect("utf8 build path"),
            "-DBUILD_SHARED_LIBS=OFF",
            "-DBUILD_BULLET2_DEMOS=OFF",
            "-DBUILD_CPU_DEMOS=OFF",
            "-DBUILD_OPENGL3_DEMOS=OFF",
            "-DBUILD_EXTRAS=OFF",
            "-DINSTALL_LIBS=OFF",
        ])
        .arg(bullet_arg)
        .status()
        .expect("CMake is required for the bullet-backend feature");
    if !cmake.success() {
        panic!("CMake configuration for Bullet failed");
    }
    let built = Command::new("cmake")
        .args([
            "--build",
            build.to_str().expect("utf8 build path"),
            "--target",
            "openrage_bullet_bridge",
            "--config",
            "Release",
        ])
        .status()
        .expect("CMake build is required for the bullet-backend feature");
    if !built.success() {
        panic!("Bullet bridge build failed");
    }

    let release = build.join("lib/Release");
    println!("cargo:rustc-link-search=native={}", build.display());
    println!("cargo:rustc-link-search=native={}", release.display());
    println!("cargo:rustc-link-lib=static=openrage_bullet_bridge");
    println!("cargo:rustc-link-lib=static=BulletDynamics");
    println!("cargo:rustc-link-lib=static=BulletCollision");
    println!("cargo:rustc-link-lib=static=LinearMath");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rustc-link-lib=dylib=stdc++");
    }
}
