//! Writes the expanded dictionary to `pack/french.pack`, which `build.rs` bakes into the module.

fn main() {
    let pack = harper_fr::spell::bake_pack();
    std::fs::create_dir_all("pack").unwrap();
    std::fs::write("pack/french.pack", &pack).unwrap();
    println!("pack/french.pack: {} bytes", pack.len());
}
