//! Linking of the libraries that the static TDLib depends on: OpenSSL and zlib.
//!
//! Only TDLib itself (`libtd*.a`) has to be static. Its dependencies are linked
//! statically when the TDLib prefix has their static libraries, else the shared
//! libraries of the system are found with pkg-config. The environment variable
//! `TDLIB_RS_STATIC_DEPS` forces one of the modes:
//! - `auto` (default): per library, the static one in the TDLib prefix if there is one, else the
//!   system one;
//! - `static`: the static libraries of the TDLib prefix only, panic if one is missing;
//! - `system`: the shared libraries of the system, found with pkg-config.
//!
//! This file is shared by `build.rs` of the crate and by the `build` module.

use std::path::Path;

/// A library TDLib depends on: its pkg-config package and the libraries in it.
struct External {
    /// The name of the pkg-config package of the system library.
    package: &'static str,
    /// The names of the libraries in the TDLib prefix, as in `-l<name>`.
    libs: &'static [&'static str],
}

/// The mode of linking of the external libraries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Auto,
    Static,
    System,
}

fn mode() -> Mode {
    println!("cargo:rerun-if-env-changed=TDLIB_RS_STATIC_DEPS");
    match std::env::var("TDLIB_RS_STATIC_DEPS").as_deref() {
        Err(_) | Ok("") | Ok("auto") => Mode::Auto,
        Ok("static") => Mode::Static,
        Ok("system") => Mode::System,
        Ok(other) => panic!("TDLIB_RS_STATIC_DEPS must be auto, static or system, not {other}"),
    }
}

/// The path of the static library `name` in `lib_dir`.
fn static_path(target_os: &str, lib_dir: &str, name: &str) -> String {
    if target_os == "windows" {
        format!(r"{lib_dir}\{name}.lib")
    } else {
        format!("{lib_dir}/lib{name}.a")
    }
}

/// Print the cargo directives to link the libraries OpenSSL and zlib that the static TDLib in
/// `lib_dir` depends on.
pub fn link(target_os: &str, lib_dir: &str) {
    let externals: [External; 2] = if target_os == "windows" {
        [
            External {
                package: "openssl",
                libs: &["libssl", "libcrypto"],
            },
            External {
                package: "zlib",
                libs: &["zlib"],
            },
        ]
    } else {
        [
            External {
                package: "openssl",
                libs: &["ssl", "crypto"],
            },
            External {
                package: "zlib",
                libs: &["z"],
            },
        ]
    };
    // The system libraries are searched with pkg-config, which Windows does not have.
    let mode = if target_os == "windows" {
        Mode::Static
    } else {
        mode()
    };

    for external in externals {
        let missing: Vec<String> = external
            .libs
            .iter()
            .map(|name| static_path(target_os, lib_dir, name))
            .filter(|path| !Path::new(path).exists())
            .collect();
        if mode == Mode::Static && !missing.is_empty() {
            panic!(
                "required TDLib static libraries not found: {}",
                missing.join(", ")
            );
        }
        if mode == Mode::System || (mode == Mode::Auto && !missing.is_empty()) {
            link_system(external.package);
        } else {
            for name in external.libs {
                println!("cargo:rustc-link-lib=static={name}");
            }
        }
    }
}

/// Link the shared library of the system found with pkg-config.
fn link_system(package: &str) {
    if let Err(err) = pkg_config::Config::new().probe(package) {
        panic!(
            "no static {package} in the TDLib prefix, and the system {package} is not found with \
             pkg-config: {err}"
        );
    }
}
