use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(nsh_storekit)");
    println!("cargo:rerun-if-changed=swift/Bridge.swift");
    println!("cargo:rerun-if-env-changed=IPHONEOS_DEPLOYMENT_TARGET");
    println!("cargo:rerun-if-env-changed=MACOSX_DEPLOYMENT_TARGET");
    let target = env::var("TARGET").unwrap_or_default();
    let ios = minimum("IPHONEOS_DEPLOYMENT_TARGET", 15);
    let mac = minimum("MACOSX_DEPLOYMENT_TARGET", 12);
    let (sdk, swift_target) = match target.as_str() {
        "aarch64-apple-ios" => ("iphoneos", format!("arm64-apple-ios{ios}")),
        "aarch64-apple-ios-sim" => ("iphonesimulator", format!("arm64-apple-ios{ios}-simulator")),
        "x86_64-apple-ios" => (
            "iphonesimulator",
            format!("x86_64-apple-ios{ios}-simulator"),
        ),
        "aarch64-apple-darwin" => ("macosx", format!("arm64-apple-macos{mac}")),
        "x86_64-apple-darwin" => ("macosx", format!("x86_64-apple-macos{mac}")),
        _ => return,
    };
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let sdk_path = run("xcrun", &["--sdk", sdk, "--show-sdk-path"]);
    let status = Command::new("xcrun")
        .args(["--sdk", sdk, "swiftc", "-emit-library", "-static"])
        .args(["-parse-as-library", "-O", "-swift-version", "5"])
        .args(["-module-name", "NshPurchasesBridge"])
        .args(["-target", &swift_target, "-sdk", &sdk_path, "-o"])
        .arg(out.join("libnshpurchasesbridge.a"))
        .arg("swift/Bridge.swift")
        .status()
        .expect("run swiftc");
    assert!(status.success(), "swiftc failed on swift/Bridge.swift");
    println!("cargo:rustc-cfg=nsh_storekit");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=nshpurchasesbridge");
    println!("cargo:rustc-link-search=native={sdk_path}/usr/lib/swift");
    let swiftc = PathBuf::from(run("xcrun", &["--find", "swiftc"]));
    if let Some(toolchain) = swiftc.parent().and_then(|bin| bin.parent()) {
        let libraries = toolchain.join("lib/swift").join(sdk);
        println!("cargo:rustc-link-search=native={}", libraries.display());
    }
    // why: Swift availability checks call compiler-rt, which rustc's -nodefaultlibs leaves out.
    let runtime = match sdk {
        "iphoneos" => Some("clang_rt.ios"),
        "iphonesimulator" => Some("clang_rt.iossim"),
        _ => None,
    };
    if let Some(runtime) = runtime {
        let resources = run("xcrun", &["--sdk", sdk, "clang", "--print-resource-dir"]);
        println!("cargo:rustc-link-search=native={resources}/lib/darwin");
        println!("cargo:rustc-link-lib={runtime}");
    } else {
        // why: a macOS link target under 12 looks for Swift concurrency by @rpath.
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    }
    println!("cargo:rustc-link-lib=framework=StoreKit");
    println!("cargo:rustc-link-lib=framework=Foundation");
}

fn minimum(variable: &str, floor: u32) -> String {
    let asked = env::var(variable).ok();
    let major = |version: &str| version.split('.').next()?.parse::<u32>().ok();
    match asked {
        Some(version) if major(&version).is_some_and(|major| major >= floor) => version,
        _ => format!("{floor}.0"),
    }
}

fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program)
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("{program}: {error}"));
    assert!(out.status.success(), "{program} {args:?} failed");
    String::from_utf8(out.stdout)
        .expect("utf-8")
        .trim()
        .to_owned()
}
