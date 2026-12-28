//! Writes an MP3 file, 320 kbit/s.
use crate::play::RATE;
use mp3lame_encoder::{max_required_buffer_size, Bitrate, Builder, Encoder, FlushNoGap, InterleavedPcm, Mode, Quality};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

/// What an MP3 leaves out makes some peaks higher than they were: room for them
pub const LEVEL: f32 = 0.92;

pub struct Mp3 {
    encoder: Encoder,
    file: BufWriter<File>,
    quieter: Vec<f32>,
    bytes: Vec<u8>,
}
impl Mp3 {
    pub fn create(path: &Path, title: &str) -> Result<Self, String> {
        let encoder = || -> Result<Encoder, mp3lame_encoder::BuildError> {
            Builder::new()
                .ok_or(mp3lame_encoder::BuildError::NoMem)?
                .with_num_channels(2)?
                .with_sample_rate(RATE)?
                .with_brate(Bitrate::Kbps320)?
                .with_mode(Mode::JointStereo)?
                .with_quality(Quality::VeryNice)?
                // It would have to be written into the beginning at the end; at a constant rate nobody needs it
                .with_to_write_vbr_tag(false)?
                .build()
        };
        let encoder = encoder().map_err(|e| format!("The MP3 encoder does not start: {e}"))?;
        let mut file = BufWriter::new(File::create(path).map_err(|e| failed(&e))?);
        file.write_all(&tag(title)).map_err(|e| failed(&e))?;
        Ok(Self { encoder, file, quieter: Vec::new(), bytes: Vec::new() })
    }
    /// Interleaved stereo
    pub fn add(&mut self, sound: &[f32]) -> Result<(), String> {
        self.quieter.clear();
        self.quieter.extend(sound.iter().map(|x| x * LEVEL));
        self.bytes.clear();
        self.bytes.reserve(max_required_buffer_size(sound.len() / 2));
        self.encoder.encode_to_vec(InterleavedPcm(&self.quieter), &mut self.bytes).map_err(|e| format!("Cannot make the MP3: {e}"))?;
        self.file.write_all(&self.bytes).map_err(|e| failed(&e))
    }
    pub fn finish(mut self) -> Result<(), String> {
        self.bytes.clear();
        self.bytes.reserve(max_required_buffer_size(0));
        self.encoder.flush_to_vec::<FlushNoGap>(&mut self.bytes).map_err(|e| format!("Cannot make the MP3: {e}"))?;
        self.file.write_all(&self.bytes).and_then(|()| self.file.flush()).map_err(|e| failed(&e))
    }
}
fn failed(why: &std::io::Error) -> String {
    format!("Cannot write the MP3: {why}")
}

/// ID3 2.3, which old players read too: the title alone, by https://id3.org/id3v2.3.0
fn tag(title: &str) -> Vec<u8> {
    let text: Vec<u8> = [1, 0xff, 0xfe].into_iter().chain(title.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let mut frame = b"TIT2".to_vec();
    frame.extend((text.len() as u32).to_be_bytes());
    frame.extend([0, 0]);
    frame.extend(text);
    let size = frame.len() as u32;
    let mut tag = b"ID3\x03\0\0".to_vec();
    // Seven bits in each byte
    tag.extend([21, 14, 7, 0].map(|shift| (size >> shift & 0x7f) as u8));
    tag.extend(frame);
    tag
}
