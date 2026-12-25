use crate::download;
use anyhow::{Context, Result, anyhow};
use flate2::read::GzDecoder;
use std::{fs, io::Read, path::Path};
use tinyasr::{Files, Models};

const ENGLISH: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/english.gz"));
const VAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vad.gz"));

fn unpack(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut plain = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut plain)?;
    Ok(plain)
}

fn speech_model(dir: &Path, file: &str) -> Result<Vec<u8>> {
    if file == download::ENGLISH {
        return Ok(unpack(ENGLISH)?);
    }
    let path = dir.join(file);
    if let Ok(model) = fs::read(&path).and_then(|data| unpack(&data)) {
        return Ok(model);
    }
    let data = download::model(file)?;
    let model = unpack(&data)?;
    fs::create_dir_all(dir)?;
    fs::write(&path, data).with_context(|| format!("Cannot save {}", path.display()))?;
    Ok(model)
}

pub fn load(dir: &Path, file: &str) -> Result<Models> {
    let mut models = Models::load(Files {
        asr: &speech_model(dir, file)?,
        vad: &unpack(VAD)?,
    })
    .map_err(|e| anyhow!("{e}"))?;
    models.set_threads(2);
    Ok(models)
}
