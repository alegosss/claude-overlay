use std::{env, path::PathBuf, process::Command};

fn main() {
    slint_build::compile("ui/app.slint").expect("Slint build failed");
    embed_icon();
    build_hook();
}

/// Builds the hook program (hook/) so the overlay can carry it inside its own
/// exe and unpack it during setup: one download, one file. It gets its own
/// target dir, so it doesn't wait on the lock of the build that runs us.
fn build_hook() {
    for p in ["hook/src", "hook/Cargo.toml"] {
        println!("cargo:rerun-if-changed={p}");
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target = out.join("hook-target");
    let release = env::var("PROFILE").as_deref() == Ok("release");
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.args(["build", "--quiet", "-p", "claude-overlay-hook", "--target-dir"]).arg(&target);
    if release {
        cmd.arg("--release");
    }
    // Don't pass on what cargo set for this build script's own compile.
    for (k, _) in env::vars() {
        if k.starts_with("CARGO_") && k != "CARGO_HOME" || k == "RUSTC" || k == "RUSTC_WRAPPER" {
            cmd.env_remove(k);
        }
    }
    let ok = cmd.status().is_ok_and(|s| s.success());
    assert!(ok, "building the hook program failed");
    let exe = target.join(if release { "release" } else { "debug" }).join("claude-overlay-hook.exe");
    println!("cargo:rustc-env=HOOK_EXE={}", exe.display());
}

/// Puts assets/icon.ico into claude-overlay.exe (Explorer and desktop icon).
/// Uses windres from the GNU toolchain; set WINDRES to point at another one.
/// Without windres the build still succeeds, just without the icon.
fn embed_icon() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-env-changed=WINDRES");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let ico = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/icon.ico");
    let rc = out.join("icon.rc");
    let obj = out.join("icon.o");
    let ico = ico.to_string_lossy().replace('\\', "/");
    std::fs::write(&rc, format!("1 ICON \"{ico}\"\n")).unwrap();

    let candidates = [
        env::var("WINDRES").ok(),
        Some("windres".into()),
        Some(r"C:\msys64\ucrt64\bin\windres.exe".into()),
        Some(r"C:\msys64\mingw64\bin\windres.exe".into()),
    ];
    for windres in candidates.into_iter().flatten() {
        let ok = Command::new(&windres)
            .args(["-J", "rc", "-O", "coff", "-i"])
            .arg(&rc)
            .arg("-o")
            .arg(&obj)
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            println!("cargo:rustc-link-arg-bin=claude-overlay={}", obj.display());
            return;
        }
    }
    println!("cargo:warning=windres not found: claude-overlay.exe built without its icon");
}
