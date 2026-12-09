//! CrispASR 동적 라이브러리를 `src-tauri/frameworks/`로 복사합니다.
//!
//! `crispasr-sys`는 `@rpath/libcrispasr.1.dylib` 같은 install name으로 링크하지만
//! 하위 크레이트 바이너리까지 rpath를 전파하지 않습니다. 그래서 이 패키지의
//! 테스트 바이너리가 찾을 수 있도록 절대경로 rpath를 내고, 최종 앱 바이너리는
//! `src-tauri/build.rs`가 `@executable_path/../Frameworks`를 추가로 지정합니다.
//!
//! 빌드 산출 경로는 `links = "crispasr"` 메타데이터로 전파되는
//! `DEP_CRISPASR_LIBDIR` 환경변수에서 얻습니다 (직접 의존성으로 선언해 둠).
use std::path::{Path, PathBuf};

/// 앱 실행 시 필요한 CrispASR/ggml 동적 라이브러리 (otool install name 기준)
const REQUIRED_DYLIBS: [&str; 6] = [
    "libcrispasr.1.dylib",
    "libggml.1.dylib",
    "libggml-base.1.dylib",
    "libggml-cpu.1.dylib",
    "libggml-metal.1.dylib",
    "libggml-blas.1.dylib",
];

fn workspace_root() -> PathBuf {
    // CARGO_MANIFEST_DIR = <root>/crates/ttobak-stt
    PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn find_file_recursive(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    for entry in std::fs::read_dir(dir).ok()? {
        let entry = entry.ok()?;
        let path = entry.path();
        if path.is_file() && path.file_name().is_some_and(|n| n == name) {
            return Some(path);
        }
        if path.is_dir() {
            if let Some(found) = find_file_recursive(&path, name, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn main() {
    #[cfg(not(target_os = "macos"))]
    return;

    #[cfg(target_os = "macos")]
    {
        let root = workspace_root();
        let dest = root.join("src-tauri").join("frameworks");
        std::fs::create_dir_all(&dest).expect("frameworks 디렉터리 생성 실패");

        // DEP_CRISPASR_LIBDIR = <...>/crispasr-build/src
        let lib_dir = PathBuf::from(
            std::env::var("DEP_CRISPASR_LIBDIR")
                .expect("DEP_CRISPASR_LIBDIR가 없습니다 (crispasr-sys 직접 의존성 필요)"),
        );
        let build_root = lib_dir
            .parent()
            .expect("crispasr-build 루트 경로")
            .to_path_buf();

        for name in REQUIRED_DYLIBS {
            let src = find_file_recursive(&build_root, name, 5).unwrap_or_else(|| {
                panic!(
                    "CrispASR dylib를 찾지 못했습니다: {name} ({})",
                    build_root.display()
                )
            });
            let copied = dest.join(name);
            std::fs::copy(&src, &copied).unwrap_or_else(|e| panic!("dylib 복사 실패 {name}: {e}"));
            // Tauri 번들러가 메인 바이너리를 ad-hoc + hardened runtime으로 서명하므로,
            // 라이브러리 검증에 걸리지 않도록 dylib도 같은 옵션으로 서명합니다.
            let status = std::process::Command::new("codesign")
                .args(["--force", "--sign", "-", "--options", "runtime"])
                .arg(&copied)
                .status()
                .unwrap_or_else(|e| panic!("codesign 실행 실패 {name}: {e}"));
            assert!(status.success(), "dylib ad-hoc 서명 실패: {name}");
        }

        println!("cargo:rustc-link-arg=-Wl,-rpath,{}", dest.display());
        println!("cargo:warning=CrispASR dylibs copied to {}", dest.display());
    }
}
