# masamune-whisker-file-picker

Pick files of any type with the system document picker for [Whisker](https://whisker.rs) apps
(Android and iOS).

```rust,ignore
use masamune_whisker_file_picker::pick_files;

let picked = pick_files(true, Some(100 * 1024 * 1024)).await?;
for file in &picked.files {
    println!("{} ({:?}, {} bytes) -> {}", file.name, file.mime, file.size, file.path);
}
for name in &picked.too_large {
    println!("{name} is larger than 100 MB");
}
```

- iOS uses `UIDocumentPickerViewController`, Android the Storage Access Framework
  (`ACTION_OPEN_DOCUMENT`). Neither needs a permission, a usage description or a CNG plugin.
- Picked files are copied into `masamune_whisker_file_picker/` in the app's cache under a generated
  name. Delete a copy with `PickedFile::delete()` when it is no longer needed.
- Files larger than `max_bytes` are skipped and listed in `PickedFiles::too_large`. Both lists are
  empty when the user cancels.
- To pick and resize photos, use `masamune-whisker-image-picker`.
