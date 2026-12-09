fn main() {
    tauri_build::build();

    // CrispASR dylib 탐색 경로 (ttobak-stt/build.rs가 src-tauri/frameworks/로 복사해 둡니다).
    // - 패키징된 앱: Contents/Resources/frameworks 에 번들됩니다 (tauri.conf bundle.resources).
    // - 개발 실행(cargo/tauri dev): src-tauri/frameworks 절대경로를 사용합니다.
    #[cfg(target_os = "macos")]
    {
        let manifest_dir = std::path::PathBuf::from(
            std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"),
        );
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Resources/frameworks");
        println!(
            "cargo:rustc-link-arg=-Wl,-rpath,{}",
            manifest_dir.join("frameworks").display()
        );
    }
}
