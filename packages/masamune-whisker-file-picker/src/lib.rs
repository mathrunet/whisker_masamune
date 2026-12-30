//! Picks files of any type with the system document picker (iOS `UIDocumentPickerViewController`,
//! Android Storage Access Framework) and copies them into the app's cache.
//!
//! Neither platform needs a permission or a usage description. The copies stay until the app (or
//! the OS, when it clears the cache) deletes them; call [`PickedFile::delete`] once you are done.

use masamune_whisker_bridge::NativeModule;
pub use masamune_whisker_bridge::{NativeError, NativeResult};
use serde::Deserialize;
use serde_json::json;

fn module() -> NativeModule {
    NativeModule::new(env!("CARGO_PKG_NAME"), "FilePicker")
}

/// Whether the current target has a host implementation (Android and iOS).
pub const fn is_supported() -> bool {
    cfg!(any(target_os = "android", target_os = "ios"))
}

/// A copy of a picked file in the app's cache.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PickedFile {
    /// Absolute path of the copy. Its file name is generated; see [`PickedFile::name`].
    pub path: String,
    /// File name shown by the picker. Never use it as a path without checking it.
    pub name: String,
    /// MIME type, when the platform knows it.
    #[serde(default)]
    pub mime: Option<String>,
    /// Size in bytes.
    #[serde(default)]
    pub size: u64,
}

impl PickedFile {
    /// Deletes the copy. The original file is not touched.
    pub fn delete(&self) -> std::io::Result<()> {
        std::fs::remove_file(&self.path)
    }
}

/// The result of [`pick_files`]; both lists are empty when the user cancelled.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct PickedFiles {
    #[serde(default)]
    pub files: Vec<PickedFile>,
    /// Names of the files that were skipped because they exceed `max_bytes`.
    #[serde(default)]
    pub too_large: Vec<String>,
}

/// Lets the user pick one or more files (one when `multiple` is false).
///
/// Files larger than `max_bytes` are not kept and are reported in [`PickedFiles::too_large`].
pub async fn pick_files(multiple: bool, max_bytes: Option<u64>) -> NativeResult<PickedFiles> {
    module()
        .call_async(
            "pickFiles",
            &json!({ "multiple": multiple, "maxBytes": max_bytes }),
        )
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_the_host_result() {
        let picked: PickedFiles = serde_json::from_value(json!({
            "files": [
                { "path": "/cache/a", "name": "report.pdf", "mime": "application/pdf", "size": 12 },
                { "path": "/cache/b", "name": "data", "mime": null },
            ],
            "too_large": ["movie.mov"],
        }))
        .unwrap();
        assert_eq!(picked.files[0].mime.as_deref(), Some("application/pdf"));
        assert_eq!(picked.files[0].size, 12);
        assert_eq!(picked.files[1].mime, None);
        assert_eq!(picked.too_large, ["movie.mov"]);
    }

    #[test]
    fn delete_removes_only_the_copy() {
        let path = std::env::temp_dir().join(format!("file-picker-test-{}", std::process::id()));
        std::fs::write(&path, b"x").unwrap();
        let file = PickedFile {
            path: path.to_string_lossy().into_owned(),
            name: "../../original.txt".into(),
            mime: None,
            size: 1,
        };
        file.delete().unwrap();
        assert!(!path.exists());
        assert!(file.delete().is_err());
    }
}
