//! A whole score as it would be heard, as fast as it can be made.
use super::limiter::{Limiter, AHEAD};
use super::mixer::Program;
use super::prepared::Prepared;
use super::score::Part;
use super::RATE;
use std::sync::Arc;

const BLOCK: usize = 8192;

/// Gives the sound piece by piece, interleaved stereo, and how much of it that was so far, 0..1.
/// A track is in the memory only while it is heard, and just before
pub fn record(parts: Vec<Part>, mut take: impl FnMut(&[f32], f64) -> Result<(), String>) -> Result<(), String> {
    let parts = Arc::new(parts);
    let made = Prepared::default();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| parts[a].at.total_cmp(&parts[b].at));
    let mut order = order.into_iter().peekable();
    let mut program = Program::new(0, parts.clone(), |_| None);
    let (mut limiter, mut late, mut frame) = (Limiter::default(), AHEAD, 0);
    let mut block = vec![0.0; BLOCK * 2];
    std::thread::scope(|threads| loop {
        while let Some(i) = order.next_if(|&i| parts[i].at * f64::from(RATE) < (frame + BLOCK) as f64) {
            // The one after it is made meanwhile
            if let Some(&after) = order.peek() {
                let (made, parts) = (&made, &parts);
                threads.spawn(move || drop(made.get(&parts[after])));
            }
            program.fill(i, made.get(&parts[i])?);
            made.keep_only(order.peek().map(|&after| &parts[after]).into_iter());
        }
        let total = (program.seconds() * f64::from(RATE)).round() as usize;
        // What the limiter holds back comes out after the end
        let left = (total + AHEAD).saturating_sub(frame).min(BLOCK);
        if left == 0 {
            return Ok(());
        }
        let out = &mut block[..left * 2];
        out.fill(0.0);
        program.render(out);
        program.let_go();
        limiter.run(out);
        let skip = late.min(left);
        late -= skip;
        frame += left;
        take(&out[skip * 2..], frame as f64 / (total + AHEAD) as f64)?;
    })
}
