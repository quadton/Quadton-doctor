#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--diagnostics") {
        std::process::exit(quadton_doctor_lib::diagnostics());
    }
    quadton_doctor_lib::run();
}
