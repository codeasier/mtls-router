use std::{env, path::PathBuf, process::Command};
mod client_build {
    include!("../../scripts/client-build.rs");
}
fn main() {
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let repo = manifest.parent().unwrap().parent().unwrap();
    let release = env::var("RELEASE_BUILD").ok().as_deref() == Some("1");
    println!("cargo:rerun-if-changed=../../scripts/client-build.rs");
    for key in [
        "VERSION",
        "DEPLOYMENT_ID",
        "RELEASE_BUILD",
        "MANAGEMENT_PROTOCOL_VERSION",
        "UPSTREAM_URL",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let version = env::var("VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").into());
    let deployment = env::var("DEPLOYMENT_ID").unwrap_or_else(|_| "dev".into());
    let protocol = env::var("MANAGEMENT_PROTOCOL_VERSION").unwrap_or_else(|_| "4".into());
    client_build::validate(
        release,
        &version,
        &deployment,
        &protocol,
        env::var("UPSTREAM_URL").ok().as_deref(),
    );
    let commit = Command::new("git")
        .args([
            "-C",
            &repo.to_string_lossy(),
            "rev-parse",
            "--short",
            "HEAD",
        ])
        .output()
        .ok()
        .filter(|v| v.status.success())
        .map(|v| String::from_utf8_lossy(&v.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=ROUTER_VERSION={version}");
    println!("cargo:rustc-env=ROUTER_DEPLOYMENT_ID={deployment}");
    println!("cargo:rustc-env=ROUTER_COMMIT={commit}");
    println!(
        "cargo:rustc-env=ROUTER_TARGET={}",
        env::var("TARGET").unwrap()
    );
}
