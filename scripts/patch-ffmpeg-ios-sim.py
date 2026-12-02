#!/usr/bin/env python3
"""Keep ffmpeg-sys-next's host tools native when building for the iOS simulator.

Xcode runs the Tauri Rust build from a script phase with SDKROOT pointing at
the iPhoneSimulator SDK. ffmpeg's `make` compiles a few helper programs
(libswscale/aarch64/ops_asmgen, ...) with the host compiler, and Apple clang
inherits SDKROOT, so those helpers are emitted as simulator binaries. The
build then tries to execute them on the runner and dyld aborts with:

    dyld: DYLD_ROOT_PATH not set for simulator program

Strip SDKROOT from make's environment. The target build is unaffected:
ffmpeg-sys-next already passes --sysroot and --target explicitly, so the
actual simulator libraries still compile against the simulator SDK.
"""

import sys


def replace(content: str, old: str, new: str, label: str) -> str:
    if old not in content:
        raise SystemExit(
            f"ERROR: could not find expected code in ffmpeg-sys-next build.rs ({label}). "
            "The dependency version may have changed; update this patch script."
        )
    return content.replace(old, new)


path = sys.argv[1]
with open(path) as f:
    content = f.read()

if 'env_remove("SDKROOT")' in content:
    print("ffmpeg-sys-next build.rs already patched, skipping")
    sys.exit(0)

old = """    // run make
    if !Command::new("make")
        .arg("-j")
        .arg(num_cpus::get().to_string())
        .current_dir(source())
        .status()?"""
new = """    // run make
    if !Command::new("make")
        .arg("-j")
        .arg(num_cpus::get().to_string())
        .current_dir(source())
        // Xcode sets SDKROOT=iphonesimulator for the surrounding build; the
        // host tools must not inherit it or they become unrunnable on the host.
        .env_remove("SDKROOT")
        .status()?"""
content = replace(content, old, new, "make host tools")

with open(path, "w") as f:
    f.write(content)
print("Patched ffmpeg-sys-next build.rs successfully")
