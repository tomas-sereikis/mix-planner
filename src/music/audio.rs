//! Decoding. Analysis and playback use the same decoder, so a grid always lines up with what is heard.
use super::speed::SpeedCurve;
use signalsmith_stretch::Stretch;
use std::fs::File;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

pub struct Pcm {
    pub rate: u32,
    /// Interleaved stereo
    pub data: Vec<f32>,
}

pub fn decode(path: &Path) -> Result<Pcm, String> {
    read(path, None).map(|r| r.0)
}
/// So many whole seconds of a file from a second on, without what is before, and the frames of all of it if the file tells
pub fn decode_piece(path: &Path, from: u32, seconds: u32) -> Result<(Pcm, Option<u64>), String> {
    read(path, Some((from, seconds)))
}
fn read(path: &Path, piece: Option<(u32, u32)>) -> Result<(Pcm, Option<u64>), String> {
    let err = |e: Error| format!("{}: {e}", path.display());
    let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let options = FormatOptions { enable_gapless: true, ..Default::default() };
    let mut format = symphonia::default::get_probe().format(&hint, stream, &options, &MetadataOptions::default()).map_err(err)?.format;
    let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("no audio track")?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs().make(&track.codec_params, &DecoderOptions::default()).map_err(err)?;
    let mut pcm = Pcm { rate: track.codec_params.sample_rate.unwrap_or(44100), data: Vec::new() };
    let frames = track.codec_params.n_frames;
    // Room for all of it at once; what a damaged file tells is not believed beyond two hours
    let seconds = piece.map_or(7200, |(_, seconds)| seconds);
    pcm.data.reserve(frames.unwrap_or(0).min(u64::from(seconds) * u64::from(pcm.rate)) as usize * 2);
    let mut buffer: Option<SampleBuffer<f32>> = None;
    let wanted = piece.map(|(from, seconds)| (u64::from(from * pcm.rate), (seconds * pcm.rate) as usize));
    // A little earlier: some decoders need what was before
    if let Some((first, _)) = wanted.filter(|w| w.0 > 0) {
        let ts = first.saturating_sub(u64::from(pcm.rate) / 4);
        format.seek(SeekMode::Accurate, SeekTo::TimeStamp { ts, track_id: id }).map_err(err)?;
        decoder.reset();
    }
    // Where the first decoded frame is in the file
    let mut began = None;
    // The end of the file; a damaged tail keeps what was decoded before it
    while let Ok(packet) = format.next_packet() {
        if packet.track_id() != id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(Error::DecodeError(_)) => continue,
            Err(e) => return Err(err(e)),
        };
        began.get_or_insert(packet.ts());
        let spec = *decoded.spec();
        pcm.rate = spec.rate;
        let need = decoded.capacity();
        if buffer.as_ref().is_none_or(|b| b.capacity() < need * spec.channels.count()) {
            buffer = Some(SampleBuffer::new(need as u64, spec));
        }
        let buf = buffer.as_mut().unwrap();
        buf.copy_interleaved_ref(decoded);
        match spec.channels.count() {
            2 => pcm.data.extend_from_slice(buf.samples()),
            1 => pcm.data.extend(buf.samples().iter().flat_map(|&s| [s, s])),
            n => pcm.data.extend(buf.samples().chunks_exact(n).flat_map(|c| [c[0], c[1]])),
        }
        if wanted.is_some_and(|(first, long)| pcm.data.len() / 2 >= (first.saturating_sub(began.unwrap_or(0))) as usize + long) {
            break;
        }
    }
    if let (Some((first, long)), Some(began)) = (wanted, began) {
        let before = first.checked_sub(began).ok_or("the place could not be found")? as usize;
        pcm.data.drain(..(before * 2).min(pcm.data.len()));
        pcm.data.truncate(long * 2);
    }
    if pcm.data.is_empty() {
        return Err(format!("{}: no audio could be decoded", path.display()));
    }
    Ok((pcm, frames))
}

impl Pcm {
    pub fn seconds(&self) -> f64 {
        self.data.len() as f64 / 2.0 / self.rate as f64
    }

    /// Mono at `rate`, low-passed first so nothing folds back.
    pub fn mono(&self, rate: u32) -> Vec<f32> {
        let mut x: Vec<f32> = self.data.as_chunks::<2>().0.iter().map(|c| (c[0] + c[1]) * 0.5).collect();
        if rate < self.rate {
            for q in [0.541, 1.307] {
                Biquad::low(rate as f64 * 0.45, q, self.rate as f64).run(&mut x);
            }
        }
        let step = self.rate as f64 / rate as f64;
        let n = (x.len() as f64 / step) as usize;
        (0..n)
            .map(|i| {
                let p = i as f64 * step;
                let (a, f) = (p as usize, p.fract() as f32);
                x[a] * (1.0 - f) + x.get(a + 1).copied().unwrap_or(0.0) * f
            })
            .collect()
    }

    /// Faster or slower with the pitch kept (key lock). What was at `t` seconds is then at `speed.time_of(t)`.
    pub fn at_speed(self, speed: &SpeedCurve) -> Self {
        self.at_speed_and_pitch(speed, |_| 0, false)
    }
    /// The same, and at each second so many semitones higher. `shifted`: whether it is anywhere
    pub fn at_speed_and_pitch(self, speed: &SpeedCurve, semitones: impl Fn(f64) -> i32, shifted: bool) -> Self {
        // Chosen with `cargo run --example keylock`: the library's own preset puts bass notes up to half a semitone off
        let ms = |n: usize| self.rate as usize * n / 1000;
        let mut stretch = Stretch::new(2, ms(200), ms(40));
        let frames = (speed.time_of(self.seconds()) * self.rate as f64).round() as usize;
        match speed.as_constant() {
            Some(v) if (v - 1.0).abs() < 1e-6 && !shifted => self,
            // Too short to stretch
            _ if frames <= 2 * stretch.output_latency() => self,
            Some(_) if !shifted => {
                let mut data = vec![0.0; frames * 2];
                stretch.exact(&self.data, &mut data);
                Self { rate: self.rate, data }
            }
            _ => self.in_steps(speed, semitones, &mut stretch, frames),
        }
    }

    /// In small steps, each at the speed and pitch of its place
    fn in_steps(self, speed: &SpeedCurve, semitones: impl Fn(f64) -> i32, stretch: &mut Stretch, frames: usize) -> Self {
        const STEP: usize = 1024;
        /// Above this the overtones are moved along instead of multiplied: hats stay hats
        const TONAL: f32 = 8000.0;
        let (ahead, late) = (stretch.input_latency(), stretch.output_latency());
        let rate = self.rate as f64;
        let mut input = self.data;
        input.resize(input.len() + (ahead + 2 * STEP) * 2 * 6, 0.0);
        let last = input.len() / 2;
        // Input wanted once `n` frames have come out
        let fed = |n: usize| ((speed.place_at(n as f64 / rate) * rate).round().max(0.0) as usize + ahead).min(last);
        let mut out = vec![0.0; (frames + late) * 2];
        let mut now = semitones(speed.place_at(0.0));
        let limit = Some(TONAL / rate as f32);
        stretch.set_transpose_factor_semitones(now as f32, limit);
        stretch.seek(&input[..fed(0) * 2], (fed(STEP) - fed(0)) as f64 / STEP as f64);
        for from in (0..frames).step_by(STEP) {
            let to = (from + STEP).min(frames);
            let wanted = semitones(speed.place_at((from + STEP / 2) as f64 / rate));
            if wanted != now {
                now = wanted;
                stretch.set_transpose_factor_semitones(now as f32, limit);
            }
            stretch.process(&input[fed(from) * 2..fed(to) * 2], &mut out[from * 2..to * 2]);
        }
        stretch.flush(&mut out[frames * 2..]);
        out.drain(..late * 2);
        Self { rate: self.rate, data: out }
    }

    /// Stretching moves the peaks a little, so the player's copy is made quieter first instead of being clipped
    pub fn quieter(mut self, gain: f32) -> Self {
        self.data.iter_mut().for_each(|s| *s *= gain);
        self
    }

    /// 16-bit WAV, for tests and listening to what was measured
    pub fn wav(&self) -> Vec<u8> {
        let bytes = (self.data.len() * 2) as u32;
        let mut out = Vec::with_capacity(44 + bytes as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + bytes).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&self.rate.to_le_bytes());
        out.extend_from_slice(&(self.rate * 4).to_le_bytes());
        out.extend_from_slice(&4u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&bytes.to_le_bytes());
        for s in &self.data {
            out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        out
    }
}

/// Second-order filter (RBJ cookbook)
pub struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
}

impl Biquad {
    pub fn low(freq: f64, q: f64, rate: f64) -> Self {
        let (s, c) = (std::f64::consts::TAU * freq / rate).sin_cos();
        let (al, a0) = (s / 2.0 / q, 1.0 + s / 2.0 / q);
        Self { b: [(1.0 - c) / 2.0 / a0, (1.0 - c) / a0, (1.0 - c) / 2.0 / a0], a: [-2.0 * c / a0, (1.0 - al) / a0] }
    }
    pub fn high(freq: f64, q: f64, rate: f64) -> Self {
        let (s, c) = (std::f64::consts::TAU * freq / rate).sin_cos();
        let (al, a0) = (s / 2.0 / q, 1.0 + s / 2.0 / q);
        Self { b: [(1.0 + c) / 2.0 / a0, -(1.0 + c) / a0, (1.0 + c) / 2.0 / a0], a: [-2.0 * c / a0, (1.0 - al) / a0] }
    }
    pub fn run(&self, x: &mut [f32]) {
        let (mut z1, mut z2) = (0.0f64, 0.0f64);
        for s in x {
            let i = *s as f64;
            let o = self.b[0] * i + z1;
            z1 = self.b[1] * i - self.a[0] * o + z2;
            z2 = self.b[2] * i - self.a[1] * o;
            *s = o as f32;
        }
    }
}
