#!/usr/bin/cargo-script


use std::ffi::OsStr;
use std::{fs, env};
use std::path::Path;
use std::process::Command;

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
    compile_shaders();
}