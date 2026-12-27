/// Everything the windows can ask Ivy's program for (`generate_handler!` in src/lib.rs). Which window may ask for what is in
/// capabilities/: Tauri refuses the rest. The test `every_window_may_do_what_it_does` compares all of them.
const COMMANDS: &[&str] = &[
    "get_settings",
    "save_settings",
    "get_history",
    "delete_history_entry",
    "repaste_transcript",
    "list_audio_input_devices",
    "minimize_main",
    "toggle_maximize_main",
    "close_main",
    "show_main_window",
    "hide_capsule_window",
    "set_wizard_active",
    "retry_transcription",
    "set_text_tone",
    "warm_rewriter",
    "aim_tone",
    "rewrite_model_status",
    "download_rewrite_model",
    "clear_all_history",
    "get_user_stats",
    "extract_audio",
    "start_manual_dictation",
    "stop_manual_dictation",
    "pause_ivy",
    "resume_ivy",
    "get_pause",
    "where_ivy_runs",
    "speed_test",
    "hold_still",
    "test_this_pc",
    "cancel_dictation",
    "model_status",
    "retry_model_download",
    "check_for_update",
    "install_update",
    "is_store_app",
    "open_store_page",
    "open_support_page",
    "get_hotkey_problem",
];

fn main() {
    let app = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(app)).expect("couldn't prepare the app's rights and icons");
}
