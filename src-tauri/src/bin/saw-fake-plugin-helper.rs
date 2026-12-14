#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    use saw_plugin_host::{audio_unit, fake, link};
    let args: Vec<String> = std::env::args().skip(1).collect();
    link::serve([audio_unit::FORMAT, fake::FORMAT], &args)
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("saw-fake-plugin-helper hosts plugins on macOS only");
}
