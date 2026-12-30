#![cfg_attr(not(test), windows_subsystem = "windows")]
mod audio;
mod config;
mod draw;
mod files;
mod gpu;
mod lang;
mod player;
mod process_audio;
mod ring;
mod session;
mod startup;
mod storage;
mod studio;
#[cfg(test)]
mod tests;
mod ui;
mod view;
mod youtube;
fn main() {
    ui::run();
}
