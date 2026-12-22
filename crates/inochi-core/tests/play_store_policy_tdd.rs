//! TDD compliance test suite verifying Google Play Console policy & technical
//! requirements (excluding app signing).

use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

#[test]
fn req_play_01_target_and_compile_sdk_36_and_64bit_abi() {
    let gradle = fs::read_to_string(repo_root().join("android/app/build.gradle.kts"))
        .expect("read app/build.gradle.kts");
    assert!(gradle.contains("compileSdk = 36"), "compileSdk must be 36");
    assert!(gradle.contains("targetSdk = 36"), "targetSdk must be 36");
    assert!(gradle.contains("minSdk = 26"), "minSdk must be >= 26");
    assert!(gradle.contains("arm64-v8a"), "must target 64-bit arm64-v8a");
}

#[test]
fn req_play_02_16kb_page_size_alignment_configured() {
    let cargo_cfg = fs::read_to_string(repo_root().join(".cargo/config.toml"))
        .expect("read .cargo/config.toml");
    assert!(
        cargo_cfg.contains("aarch64-linux-android"),
        "missing aarch64-linux-android target config"
    );
    assert!(
        cargo_cfg.contains("max-page-size=16384"),
        "missing 16 KB ELF page size linker flag"
    );

    let gradle = fs::read_to_string(repo_root().join("android/app/build.gradle.kts"))
        .expect("read app/build.gradle.kts");
    assert!(
        gradle.contains("useLegacyPackaging = false"),
        "must set useLegacyPackaging = false for 16 KB alignment"
    );
}

#[test]
fn req_play_03_aab_bundle_build_in_ci() {
    let ci = fs::read_to_string(repo_root().join(".github/workflows/android-apk.yml"))
        .expect("read android-apk.yml");
    assert!(
        ci.contains("bundleRelease"),
        "CI must build .aab via gradle bundleRelease"
    );
    assert!(
        ci.contains("readelf"),
        "CI must verify 16 KB ELF alignment with readelf"
    );
    assert!(
        ci.contains(".aab"),
        "CI must upload .aab artifact"
    );
}

#[test]
fn req_play_04_adaptive_launcher_icon_present() {
    let root = repo_root();
    let manifest = fs::read_to_string(root.join("android/app/src/main/AndroidManifest.xml"))
        .expect("read AndroidManifest.xml");
    assert!(manifest.contains(r#"android:icon="@mipmap/ic_launcher""#));
    assert!(manifest.contains(r#"android:roundIcon="@mipmap/ic_launcher_round""#));
    assert!(root
        .join("android/app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml")
        .exists());
    assert!(root
        .join("android/app/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml")
        .exists());
}

#[test]
fn req_play_05_no_restricted_permissions_saf_only() {
    let manifest = fs::read_to_string(repo_root().join("android/app/src/main/AndroidManifest.xml"))
        .expect("read AndroidManifest.xml");
    for forbidden in [
        "READ_EXTERNAL_STORAGE",
        "WRITE_EXTERNAL_STORAGE",
        "MANAGE_EXTERNAL_STORAGE",
        "android.permission.INTERNET",
        "ACCESS_FINE_LOCATION",
        "android.permission.CAMERA",
    ] {
        assert!(
            !manifest.contains(forbidden),
            "restricted permission {forbidden} must not be declared"
        );
    }
}

#[test]
fn req_play_06_backup_and_data_extraction_rules() {
    let root = repo_root();
    let manifest = fs::read_to_string(root.join("android/app/src/main/AndroidManifest.xml"))
        .expect("read AndroidManifest.xml");
    assert!(manifest.contains(r#"android:dataExtractionRules="@xml/data_extraction_rules""#));
    assert!(manifest.contains(r#"android:fullBackupContent="@xml/backup_rules""#));
    assert!(root
        .join("android/app/src/main/res/xml/data_extraction_rules.xml")
        .exists());
    assert!(root
        .join("android/app/src/main/res/xml/backup_rules.xml")
        .exists());
}

#[test]
fn req_play_07_large_screen_resizability_and_predictive_back() {
    let manifest = fs::read_to_string(repo_root().join("android/app/src/main/AndroidManifest.xml"))
        .expect("read AndroidManifest.xml");
    assert!(manifest.contains(r#"android:resizeableActivity="true""#));
    assert!(manifest.contains(r#"android:enableOnBackInvokedCallback="true""#));
    assert!(manifest.contains(r#"android:exported="true""#));
}

#[test]
fn req_play_08_proguard_jni_rules_and_debug_symbols() {
    let root = repo_root();
    let proguard = fs::read_to_string(root.join("android/app/proguard-rules.pro"))
        .expect("read proguard-rules.pro");
    assert!(proguard.contains("com.inochi.creator.InochiActivity"));
    assert!(proguard.contains("nativeOnFileOpened"));

    let gradle = fs::read_to_string(root.join("android/app/build.gradle.kts"))
        .expect("read app/build.gradle.kts");
    assert!(gradle.contains("isMinifyEnabled = true"));
    assert!(gradle.contains("debugSymbolLevel"));
}

#[test]
fn req_play_09_privacy_policy_and_data_safety_doc() {
    let policy = fs::read_to_string(repo_root().join("docs/privacy-policy.md"))
        .expect("read docs/privacy-policy.md");
    assert!(policy.contains("Storage Access Framework"));
    assert!(policy.contains("Data Safety"));
}
