//! Model files in the app's folder, by the ending of their names, each with its checksum. None is loaded: a model file can run
//! code when it is (`crate::model_files`).

use sha2::Digest as _;
use std::io::Read as _;
use std::path::Path;

/// Endings only models are saved under.
const MODELS: &[&str] = &[
    "safetensors",
    "gguf",
    "ggml",
    "onnx",
    "pt",
    "pth",
    "ckpt",
    "keras",
    "tflite",
    "mlmodel",
    "pte",
];
/// Endings models are saved under, and other things too.
const MAYBE: &[&str] = &["pkl", "pickle", "joblib", "h5", "bin"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Model,
    /// Its name's ending is used for other files as well.
    Maybe,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFile {
    pub path: String,
    pub kind: Kind,
    /// Of the file, or of the one a Git LFS pointer stands for, as the pointer gives it.
    pub sha256: Option<String>,
    pub pointer: bool,
}

pub fn kind(relative: &str) -> Option<Kind> {
    let ending = Path::new(relative).extension()?.to_str()?.to_lowercase();
    if MODELS.contains(&ending.as_str()) {
        Some(Kind::Model)
    } else if MAYBE.contains(&ending.as_str()) {
        Some(Kind::Maybe)
    } else {
        None
    }
}

const POINTER: &[u8] = b"version https://git-lfs";
/// More than any pointer holds. Git LFS says one is under 1,024 bytes.
const LONGEST_POINTER: u64 = 1024;

pub fn read(path: &Path, relative: &str, kind: Kind) -> std::io::Result<ModelFile> {
    let mut file = std::fs::File::open(path)?;
    let small = file.metadata()?.len() < LONGEST_POINTER;
    let mut hash = sha2::Sha256::new();
    let mut first = Vec::new();
    let mut part = vec![0u8; 1024 * 1024];
    loop {
        let read = file.read(&mut part)?;
        if read == 0 {
            break;
        }
        if small {
            first.extend_from_slice(&part[..read]);
        }
        hash.update(&part[..read]);
    }
    let pointer = first.starts_with(POINTER);
    let sha256 = if pointer {
        let text = String::from_utf8_lossy(&first);
        (text.lines())
            .find_map(|l| l.strip_prefix("oid sha256:"))
            .map(|oid| oid.trim().to_lowercase())
            .filter(|oid| oid.len() == 64 && oid.chars().all(|c| c.is_ascii_hexdigit()))
    } else {
        Some(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
    };
    Ok(ModelFile {
        path: relative.to_owned(),
        kind,
        sha256,
        pointer,
    })
}

impl ModelFile {
    pub fn about(&self) -> String {
        let mut out = "A file in the app's folder, listed by its name's ending. It was not loaded."
            .to_owned();
        if self.kind == Kind::Maybe {
            out.push_str(" Other files have that ending too, so it may not be a model.");
        }
        if self.pointer {
            out.push_str(match self.sha256 {
                Some(_) => {
                    " It is a Git LFS pointer: the model is not here, and the checksum is the one the pointer gives for it."
                }
                None => " It is a Git LFS pointer that gives no checksum, and the model is not here.",
            });
        }
        out
    }
}
