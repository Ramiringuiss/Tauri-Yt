fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&["update_presence", "clear_presence"]),
        ),
    )
    .expect("error while running tauri build script");
}
