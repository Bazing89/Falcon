use std::path::{Path, PathBuf};

pub const TOKEN_VAR: &str = "FALCON_ATTACH_TOKEN";
pub const BRIEF: &str = "You work inside Falcon on the design in front of the person. Name parts U1, pads U1.3, nets +3V3, layers F.Cu. In scripts write lengths with mm(). The person reviews each change or the whole run. A proposal waits for their decision. Answer in two or three plain sentences.";
pub const MAX_LINE_BYTES: usize = 4 * 1024 * 1024;
pub const DEFAULT_PORT: u16 = 47913;

pub fn token_file(folder: &Path, port: u16) -> PathBuf {
    folder.join(format!("attach-{port}.token"))
}

pub fn tool_name(name: &str) -> String {
    name.replace('.', "_")
}
