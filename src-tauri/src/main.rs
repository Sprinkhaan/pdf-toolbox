#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod pdf;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            pdf::open_pdf,
            pdf::pdf_preview,
            pdf::save_pdf
        ])
        .run(tauri::generate_context!())
        .expect("PDF Toolbox kon niet starten");
}
