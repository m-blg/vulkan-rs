use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;
use std::{env, fs};

fn compile_shaders() {
    for entry in fs::read_dir(Path::new("shaders/src")).unwrap() {
        if let Ok(shader_name) = entry {
            // println!("cargo:warning={}", shader_name.path().to_str().unwrap()); // @debug
            let _ = Command::new("glslc")
                .args(&[
                    &shader_name.path().as_os_str(),
                    &OsStr::new("-o"),
                    &Path::new("shaders/spv")
                        .join(shader_name.file_name())
                        .as_os_str(),
                ])
                .status();
        }
    }
}

fn main() {
    // if let Some(val) = env::var_os("COMPILE_SHADERS") {
    //     println!("cargo:warning={}", val.to_str().unwrap()); // @debug
    //     if val == "1" {
    //         compile_shaders();
    //     }
    // }

    if env::var("COMPILE_SHADERS").is_ok_and(|val| {
        println!("cargo:warning={}", &val); // @debug
        val == "1"
    }) {
        // compile_shaders();
    }

    // let s = env::var("COMPILE_SHADERS").unwrap();
    // if s == "1" {
    //     compile_shaders();
    // }
}
