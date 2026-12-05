fn main() {
    // sidecar（守护进程）在 CI 里先构建再放到 `binaries/desop-watchdog-<triple>[.exe]`，
    // 本地开发往往没有这个文件；tauri-build 找不到就会让整个构建失败。
    // 缺文件时用 `TAURI_CONFIG` 覆盖掉 `bundle.externalBin`，让日常 `cargo test` 不受影响。
    // 打包（`xtask package --check`）会单独校验这条声明确实存在。
    let target = std::env::var("TARGET").unwrap_or_default();
    let sidecar = format!(
        "binaries/desop-watchdog-{target}{}",
        if target.contains("windows") {
            ".exe"
        } else {
            ""
        }
    );
    println!("cargo:rerun-if-changed={sidecar}");
    if !std::path::Path::new(&sidecar).is_file() {
        println!("cargo:warning=sidecar 缺失（{sidecar}），本次构建跳过 bundle.externalBin");
        std::env::set_var("TAURI_CONFIG", r#"{"bundle":{"externalBin":[]}}"#);
    }
    tauri_build::build();
}
