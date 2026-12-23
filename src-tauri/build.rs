use std::path::{Path, PathBuf};

fn main() {
    let attrs = tauri_build::Attributes::new()
        .plugin(
            "mdns",
            tauri_build::InlinedPlugin::new()
                .commands(&["ping", "discover"])
                .default_permission(tauri_build::DefaultPermissionRule::AllowAllCommands),
        )
        .plugin(
            "permission",
            tauri_build::InlinedPlugin::new()
                .commands(&[
                    "requestCamera",
                    "checkPermissions",
                    "requestPermission",
                    "openSettings",
                ])
                .default_permission(tauri_build::DefaultPermissionRule::AllowAllCommands),
        );
    if let Err(e) = tauri_build::try_build(attrs) {
        eprintln!("{e:#}");
        std::process::exit(1);
    }

    stage_cef_angle_stubs();
}

// Restore the stub ANGLE libraries CEF stopped shipping.
//
// Chromium linked ANGLE statically in M151, so the libEGL / libGLESv2
// binaries in the CEF distribution became stubs with no exports that
// Chromium never loads, and CEF removed them from the distribution
// (chromiumembedded/cef commit 12add008, "distrib: Remove stub ANGLE
// binaries", see #3974). The Tauri 3.0.0-alpha.6 bundler still lists
// them as files to copy into every desktop bundle (AppImage, .deb, MSI,
// NSIS), so `tauri build` fails at bundle time with
// "Failed to copy cef file libEGL.so ... No such file or directory"
// even though the application itself builds fine.
//
// The bundler copies from the resolved CEF distribution directory
// (confirmed on Windows: release run 94 failed copying libEGL.dll out
// of %LOCALAPPDATA%\tauri-cef\<version>\cef_windows_x86_64\), so
// recreate equivalent stubs there when they are missing. The Linux
// AppImage error only names the destination (Siegu.AppDir/bin), so
// also stage the stubs next to the binary in the profile directory,
// where cef-dll-sys puts the other CEF runtime files and where older
// CEF distributions shipped these stubs anyway. Either way the
// bundler finds them. This runs in the app's build script, i.e.
// during `cargo build` and therefore before bundling starts. It only
// creates files that are absent and never overwrites a real
// distribution file.
//
// The stubs must be real shared libraries, not empty files: the .deb
// bundler runs `strip` on every copied .so and fails the build when
// strip fails. On Windows the installers only copy the files, so an
// empty file would do there, but a real DLL is built anyway so the
// files stay valid if anything ever signs or loads them.
fn stage_cef_angle_stubs() {
    let target = std::env::var("TARGET").unwrap_or_default();
    // Android and iOS use wry, macOS bundles the CEF framework rather
    // than loose files, so only desktop Linux and Windows need stubs.
    let (marker, stubs): (&str, &[&str]) = if target.contains("windows") {
        ("libcef.dll", &["libEGL.dll", "libGLESv2.dll"])
    } else if target.contains("linux") {
        ("libcef.so", &["libEGL.so", "libGLESv2.so"])
    } else {
        return;
    };

    let mut dirs = cef_distribution_dirs(marker);
    // Next to the binary as well (see header comment): the profile
    // directory is where the other CEF runtime files live at bundle
    // time.
    if let Some(profile_dir) = profile_dir() {
        if !dirs.contains(&profile_dir) {
            dirs.push(profile_dir);
        }
    }
    if dirs.is_empty() {
        // No CEF distribution resolved on this machine (e.g. `cargo check`
        // before any CEF download). Nothing to stage; bundling will
        // report a missing distribution itself if it runs.
        return;
    }

    let missing: Vec<(&Path, &str)> = dirs
        .iter()
        .flat_map(|dir| {
            stubs
                .iter()
                .filter(|stub| !dir.join(stub).is_file())
                .map(move |stub| (dir.as_path(), *stub))
        })
        .collect();
    if missing.is_empty() {
        return;
    }

    let stub_lib = match compile_angle_stub(&target) {
        Ok(path) => Some(path),
        Err(e) => {
            // Best-effort: do not break `cargo check` / dev builds when the
            // stub library cannot be compiled. The bundler will fail
            // later with its own error if the stubs are still missing.
            println!("cargo::warning=CEF stub ANGLE library could not be built ({e}); bundling may fail on the missing libEGL/libGLESv2 files");
            None
        }
    };

    for (dir, stub) in missing {
        let dest = dir.join(stub);
        if let Some(src) = &stub_lib {
            if std::fs::copy(src, &dest).is_err() {
                println!(
                    "cargo::warning=Could not stage CEF stub {} into {}",
                    dest.display(),
                    dir.display()
                );
            }
        } else if target.contains("windows") {
            // The Windows installers only copy the files, so an empty
            // file unblocks bundling. On Linux an empty .so would fail
            // the .deb bundler's `strip` step, so leave it missing there
            // rather than create a file that breaks the build later.
            if std::fs::File::create(&dest).is_err() {
                println!("cargo::warning=Could not stage CEF stub {}", dest.display());
            }
        }
    }
}

// The Cargo profile directory the binary is written to
// (target/<profile>, or target/<triple>/<profile> when cross-building),
// derived from OUT_DIR (<profile>/build/<pkg>-<hash>/out). Returns None
// when the layout does not match, so stubs are never staged into a
// guessed directory.
fn profile_dir() -> Option<PathBuf> {
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR")?);
    let profile = std::env::var("PROFILE").ok()?;
    let dir = out_dir.ancestors().nth(3)?.to_path_buf();
    if dir.file_name().is_some_and(|name| name == profile.as_str()) {
        Some(dir)
    } else {
        None
    }
}

// The CEF binary distribution(s) on this machine, as resolved by the
// Tauri CLI and the cef-dll-sys build script. Prefers the exact
// directory from cef-dll-sys's build metadata, then CEF_PATH, then the
// default per-user cache (which stores distributions as
// <version>/<os-arch>/).
fn cef_distribution_dirs(marker: &str) -> Vec<PathBuf> {
    // Exact distribution dir, from cef-dll-sys's `cargo::metadata=CEF_DIR`
    // (links = "cef_dll_wrapper").
    if let Ok(dir) = std::env::var("DEP_CEF_DLL_WRAPPER_CEF_DIR") {
        let dir = PathBuf::from(dir);
        if dir.join(marker).is_file() {
            return vec![dir];
        }
    }

    // CEF_PATH, set by the Tauri CLI for cargo builds: either a
    // distribution itself or a cache root holding <version>/<os-arch>/.
    if let Ok(cef_path) = std::env::var("CEF_PATH") {
        let cef_path = PathBuf::from(cef_path);
        if cef_path.join(marker).is_file() {
            return vec![cef_path];
        }
        let dirs = scan_cef_cache(&cef_path, marker);
        if !dirs.is_empty() {
            return dirs;
        }
    }

    // Default cache location (~/.cache/tauri-cef, %LOCALAPPDATA%\tauri-cef).
    if let Some(cache) = cef_cache_dir() {
        return scan_cef_cache(&cache, marker);
    }
    Vec::new()
}

fn cef_cache_dir() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("tauri-cef"))
    } else {
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".cache").join("tauri-cef"))
    }
}

// Every <version>/<os-arch>/ directory under a CEF cache root that
// contains the distribution marker file (libcef.so / libcef.dll).
fn scan_cef_cache(root: &Path, marker: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(versions) = std::fs::read_dir(root) else {
        return out;
    };
    for version in versions.flatten() {
        let Ok(os_archs) = std::fs::read_dir(version.path()) else {
            continue;
        };
        for os_arch in os_archs.flatten() {
            let dir = os_arch.path();
            if dir.join(marker).is_file() {
                out.push(dir);
            }
        }
    }
    out
}

// Compile a tiny shared library to use as the stub ANGLE file. Returns
// the path of the built library.
//
// Built with rustc itself (`--crate-type cdylib`), not a C compiler:
// the `cc` crate only produces static libraries, and an empty file is
// not enough on Linux because the .deb bundler runs `strip` on every
// copied .so and fails the build when strip fails.
fn compile_angle_stub(target: &str) -> Result<PathBuf, String> {
    let out_dir = std::env::var("OUT_DIR").map_err(|e| e.to_string())?;
    let out_dir = PathBuf::from(out_dir);
    let src = out_dir.join("cef_angle_stub.rs");
    std::fs::write(
        &src,
        "#[no_mangle]\npub extern \"C\" fn siegu_cef_angle_stub() {}\n",
    )
    .map_err(|e| e.to_string())?;

    let lib_name = if target.contains("windows") {
        "cef_angle_stub.dll"
    } else {
        "libcef_angle_stub.so"
    };
    let built = out_dir.join(lib_name);
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let status = std::process::Command::new(rustc)
        .args([
            "--crate-type",
            "cdylib",
            "--edition",
            "2021",
            "-C",
            "opt-level=1",
            "-C",
            "debuginfo=0",
            "-C",
            "strip=symbols",
            "-o",
        ])
        .arg(&built)
        .arg(&src)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("rustc --crate-type cdylib failed ({status})"));
    }
    if built.is_file() {
        Ok(built)
    } else {
        Err(format!("rustc produced no {lib_name} in OUT_DIR"))
    }
}
