use recorder_engine::Volume;

/// Sementara: argumen 1 volume desktop, argumen 2 volume mic (angka atau "mute").
fn main() -> recorder_engine::Result<()> {
    let mut args = std::env::args().skip(1);
    let volumes = [volume(args.next())?, volume(args.next())?];
    println!("Merekam 10 detik...");
    recorder_engine::record("recording".as_ref(), 10, volumes)?;
    println!("Selesai: recording.mp4");
    Ok(())
}

fn volume(arg: Option<String>) -> recorder_engine::Result<Volume> {
    Ok(match arg.as_deref() {
        None => Volume::default(),
        Some("mute") => Volume { muted: true, ..Default::default() },
        Some(text) => Volume { gain: text.parse()?, muted: false },
    })
}