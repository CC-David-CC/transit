#[cfg(target_arch = "wasm32")]
mod studio;

#[cfg(target_arch = "wasm32")]
fn main() {
    studio::start();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    eprintln!("Build transit-web for wasm32-unknown-unknown with Trunk.");
}
