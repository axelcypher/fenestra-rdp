//! Sets `FENESTRA_BUILD`, the build number shown next to the version: the variable of the same
//! name when it is set (CI), otherwise the number of commits (`git rev-list --count HEAD`).

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=FENESTRA_BUILD");
    println!("cargo:rerun-if-changed=.git/HEAD");
    println!("cargo:rerun-if-changed=.git/refs");
    let build = std::env::var("FENESTRA_BUILD").ok().filter(|b| !b.trim().is_empty()).or_else(|| {
        let output = Command::new("git").args(["rev-list", "--count", "HEAD"]).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    });
    if let Some(build) = build.filter(|b| b.chars().all(|c| c.is_ascii_digit()) && !b.is_empty()) {
        println!("cargo:rustc-env=FENESTRA_BUILD={build}");
    }
}
