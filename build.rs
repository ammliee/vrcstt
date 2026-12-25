#[path = "src/download.rs"]
mod download;

use std::{env, fs, path::PathBuf};

fn main() -> anyhow::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/download.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("english.gz"), download::model(download::ENGLISH)?)?;
    fs::write(out.join("vad.gz"), download::model("silero_vad.onnx.gz")?)?;
    Ok(())
}
