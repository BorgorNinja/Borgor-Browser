use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const GECKO_TAG: &str = "firefox-162.0.2-linux64";
const GECKO_ARCHIVE_NAME: &str = "firefox-162.0.2-linux-x86_64.tar.xz";
const GECKO_DEFAULT_URL: &str = "https://download-installer.cdn.mozilla.net/pub/firefox/releases/162.0.2/linux-x86_64/en-US/firefox-162.0.2.tar.xz";
const GECKO_EXPECTED_SHA256: &str =
    "3d49013a713e8b3d17782bfc691fc1990f8a29b95c6548b6916b9c7a15106a31";

fn main() {
    println!("cargo:rerun-if-changed=src/x11_preembed_shim.c");
    println!("cargo:rerun-if-env-changed=CC");
    build_x11_preembed_shim();

    println!("cargo:rerun-if-env-changed=BORGOR_GECKO_ARCHIVE");
    println!("cargo:rerun-if-env-changed=BORGOR_GECKO_URL");
    println!("cargo:rerun-if-env-changed=BORGOR_GECKO_TAG");

    if env::var_os("CARGO_FEATURE_BUNDLED_GECKO").is_none() {
        return;
    }

    let tag = env::var("BORGOR_GECKO_TAG").unwrap_or_else(|_| GECKO_TAG.to_string());

    if let Ok(custom) = env::var("BORGOR_GECKO_ARCHIVE") {
        let custom_path = PathBuf::from(&custom);
        assert!(
            custom_path.is_file(),
            "BORGOR_GECKO_ARCHIVE does not exist: {}",
            custom_path.display()
        );
        println!("cargo:rerun-if-changed={}", custom_path.display());
        let sha = compute_sha256(&custom_path);
        println!(
            "cargo:rustc-env=BORGOR_GECKO_ARCHIVE_PATH={}",
            custom_path.display()
        );
        println!("cargo:rustc-env=BORGOR_GECKO_TAG={tag}");
        println!("cargo:rustc-env=BORGOR_GECKO_SHA256={sha}");
        return;
    }

    let cache_dir = find_target_dir().join("gecko-cache");
    fs::create_dir_all(&cache_dir)
        .unwrap_or_else(|e| panic!("failed creating {}: {e}", cache_dir.display()));

    let archive_path = cache_dir.join(GECKO_ARCHIVE_NAME);
    let url = env::var("BORGOR_GECKO_URL").unwrap_or_else(|_| GECKO_DEFAULT_URL.to_string());
    let check_default_sha = url == GECKO_DEFAULT_URL;

    let mut need_download = !archive_path.is_file();
    if !need_download && check_default_sha {
        let actual = compute_sha256(&archive_path);
        if actual != GECKO_EXPECTED_SHA256 {
            eprintln!(
                "Cached Gecko archive SHA256 mismatch ({actual} != {GECKO_EXPECTED_SHA256}); re-downloading."
            );
            let _ = fs::remove_file(&archive_path);
            need_download = true;
        }
    }

    if need_download {
        let part_path = cache_dir.join(format!("{GECKO_ARCHIVE_NAME}.part-{}", std::process::id()));
        let _ = fs::remove_file(&part_path);
        download_file(&url, &part_path);

        let actual = compute_sha256(&part_path);
        if check_default_sha && actual != GECKO_EXPECTED_SHA256 {
            let _ = fs::remove_file(&part_path);
            panic!(
                "Downloaded Firefox archive SHA256 mismatch: expected {GECKO_EXPECTED_SHA256}, got {actual}"
            );
        }

        if let Err(err) = fs::rename(&part_path, &archive_path) {
            if archive_path.is_file() {
                let _ = fs::remove_file(&part_path);
            } else {
                panic!(
                    "failed moving {} to {}: {err}",
                    part_path.display(),
                    archive_path.display()
                );
            }
        }
    }

    let final_sha = compute_sha256(&archive_path);
    println!("cargo:rerun-if-changed={}", archive_path.display());
    println!(
        "cargo:rustc-env=BORGOR_GECKO_ARCHIVE_PATH={}",
        archive_path.display()
    );
    println!("cargo:rustc-env=BORGOR_GECKO_TAG={tag}");
    println!("cargo:rustc-env=BORGOR_GECKO_SHA256={final_sha}");
}

fn find_target_dir() -> PathBuf {
    if let Ok(out_dir) = env::var("OUT_DIR") {
        let out_path = PathBuf::from(out_dir);
        for ancestor in out_path.ancestors() {
            if ancestor.file_name().is_some_and(|n| n == "target")
                || ancestor.join("CACHEDIR.TAG").is_file()
            {
                return ancestor.to_path_buf();
            }
        }
    }
    PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR unset")).join("target")
}

fn download_file(url: &str, dest: &Path) {
    let curl = Command::new("curl")
        .args([
            "-fsSL",
            "--retry",
            "3",
            "--retry-delay",
            "2",
            "-o",
            &dest.to_string_lossy(),
            url,
        ])
        .status();

    if let Ok(status) = curl
        && status.success()
    {
        return;
    }

    let py = Command::new("python3")
        .args([
            "-c",
            "import sys, urllib.request; urllib.request.urlretrieve(sys.argv[1], sys.argv[2])",
            url,
            &dest.to_string_lossy(),
        ])
        .status()
        .unwrap_or_else(|e| panic!("failed downloading bundled Gecko runtime from {url}: {e}"));

    assert!(
        py.success(),
        "failed downloading bundled Gecko runtime from {url}"
    );
}

fn compute_sha256(path: &Path) -> String {
    if let Ok(out) = Command::new("sha256sum").arg(path).output()
        && out.status.success()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        if let Some(hex) = stdout.split_whitespace().next()
            && hex.len() == 64
        {
            return hex.to_ascii_lowercase();
        }
    }

    let py_out = Command::new("python3")
        .args([
            "-c",
            "import hashlib, sys; h=hashlib.sha256(); f=open(sys.argv[1],'rb');\nwhile chunk := f.read(1048576): h.update(chunk)\nprint(h.hexdigest())",
            &path.to_string_lossy(),
        ])
        .output()
        .unwrap_or_else(|e| panic!("failed hashing {}: {e}", path.display()));
    assert!(
        py_out.status.success(),
        "failed computing SHA256 for {}",
        path.display()
    );
    String::from_utf8_lossy(&py_out.stdout)
        .trim()
        .to_ascii_lowercase()
}

fn build_x11_preembed_shim() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("linux") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR unset"));
    let src = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR unset"))
        .join("src")
        .join("x11_preembed_shim.c");
    let dst = out_dir.join("libborgor_x11_shim.so");

    let mut candidates = Vec::new();
    if let Ok(cc) = env::var("CC")
        && !cc.trim().is_empty()
    {
        candidates.push(cc);
    }
    candidates.push("cc".to_string());
    candidates.push("gcc".to_string());
    candidates.push("clang".to_string());

    let mut last_err = String::new();
    for compiler in candidates {
        match Command::new(&compiler)
            .args([
                "-shared",
                "-fPIC",
                "-O2",
                "-Wall",
                "-Wextra",
                "-Werror",
                &src.to_string_lossy(),
                "-ldl",
                "-o",
                &dst.to_string_lossy(),
            ])
            .output()
        {
            Ok(out) if out.status.success() => return,
            Ok(out) => {
                last_err = format!(
                    "{compiler} failed ({}): {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr)
                );
            }
            Err(err) => {
                last_err = format!("failed running {compiler}: {err}");
            }
        }
    }

    panic!(
        "failed compiling X11 pre-embed shim {}: {last_err}",
        src.display()
    );
}

