use std::path::Path;

use ffmpeg_next::{self as ffmpeg, Packet, Rescale, format::context};

use crate::Result;

/// Memindahkan isi file ke container lain tanpa encode ulang.
pub fn remux(source: &Path, target: &Path) -> Result<()> {
    let mut input = ffmpeg::format::input(source)?;
    let mut output = ffmpeg::format::output(target)?;

    for stream in input.streams() {
        let mut copy = output.add_stream(ffmpeg::encoder::find(ffmpeg::codec::Id::None))?;
        copy.set_parameters(stream.parameters());
        // HEVC diberi tag hvc1 agar dikenali lebih banyak pemutar; lainnya dipilih container.
        let hevc = stream.parameters().id() == ffmpeg::codec::Id::HEVC;
        let tag = if hevc { u32::from_le_bytes(*b"hvc1") } else { 0 };
        // Aman: hanya menulis satu field pada parameter stream baru.
        unsafe { (*copy.parameters().as_mut_ptr()).codec_tag = tag };
    }
    output.write_header()?;

    // MKV tidak menyimpan DTS: paket awal video ber-B-frame ditahan sampai DTS pertama muncul.
    let mut held: Vec<Vec<Packet>> = input.streams().map(|_| Vec::new()).collect();
    loop {
        let mut packet = Packet::empty();
        match packet.read(&mut input) {
            Ok(()) => {}
            Err(ffmpeg::Error::Eof) => break,
            Err(error) => return Err(error.into()),
        }
        let index = packet.stream();
        let Some(dts) = packet.dts() else {
            held[index].push(packet);
            continue;
        };
        for early in fill_dts(&input, std::mem::take(&mut held[index]), dts)? {
            write(&input, &mut output, early)?;
        }
        write(&input, &mut output, packet)?;
    }

    // File sangat pendek bisa habis sebelum ada DTS sama sekali.
    for packets in held {
        let Some(pts) = packets.first().and_then(|packet| packet.pts()) else {
            continue;
        };
        for packet in fill_dts(&input, packets, pts)? {
            write(&input, &mut output, packet)?;
        }
    }
    output.write_trailer()?;
    Ok(())
}

/// Memberi DTS mundur satu frame per paket, berakhir tepat sebelum `next`.
fn fill_dts(input: &context::Input, mut packets: Vec<Packet>, next: i64) -> Result<Vec<Packet>> {
    if let Some(first) = packets.first() {
        let stream = input.stream(first.stream()).ok_or("stream not found")?;
        let step = 1i64.rescale(stream.rate().invert(), stream.time_base()).max(1);
        for (back, packet) in packets.iter_mut().rev().enumerate() {
            packet.set_dts(Some(next - (back as i64 + 1) * step));
        }
    }
    Ok(packets)
}

fn write(input: &context::Input, output: &mut context::Output, mut packet: Packet) -> Result<()> {
    let index = packet.stream();
    let from = input.stream(index).ok_or("stream not found")?.time_base();
    let to = output.stream(index).ok_or("stream not found")?.time_base();
    packet.rescale_ts(from, to);
    packet.set_position(-1);
    packet.write_interleaved(output)?;
    Ok(())
}