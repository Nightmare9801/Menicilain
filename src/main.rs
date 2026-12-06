pub(crate) mod AI;
pub(crate) mod AITask;
pub(crate) mod Accessor;
pub(crate) mod Anomaly;
pub(crate) mod BlockadeMessage;
pub(crate) mod Direction;
pub(crate) mod DoorMessage;
pub(crate) mod Environ;
pub(crate) mod Floor;
pub(crate) mod GameOutcome;
pub(crate) mod Inbox;
pub(crate) mod Log;
pub(crate) mod LogAction;
pub(crate) mod Logger;
pub(crate) mod Message;
pub(crate) mod MessageKind;
pub(crate) mod Player;
pub(crate) mod Position;
pub(crate) mod Sector;
mod ShriekerMessage;
pub(crate) mod Shriekers;
pub(crate) mod Terminal;
pub(crate) mod Trust;
pub(crate) mod Type;
pub(crate) mod profile;
pub(crate) mod App;
pub(crate) mod Comms;

use dioxus::{desktop::{Config, WindowBuilder}, prelude::*};


pub fn main() {
    let window = WindowBuilder::new()
        .with_title("MENICILAIN // MAINFRAME TERMINAL")
        .with_maximized(true);

    let cfg = Config::new()
        .with_window(window)
        .with_menu(None);

    dioxus::LaunchBuilder::desktop()
        .with_cfg(cfg)
        .launch(App::App);
}