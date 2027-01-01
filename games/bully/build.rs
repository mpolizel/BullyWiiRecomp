//! Gives the game's program, and so its window, the Wii recomps' icon (`tools/port/recomp.ico`).

#[path = "../../launcher/icon_resource.rs"]
mod icon_resource;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    icon_resource::embed(std::path::Path::new("../../tools/port/recomp.ico"));
}
