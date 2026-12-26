/// What going from one key to another does
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRelation {
    Same,
    /// A step on the wheel either way, or the other mode at the same place
    Neighbour,
    /// Up a whole tone
    Boost,
    /// Up a semitone
    Lift,
    /// The other mode a step away, or on the same note
    Mood,
    /// Down a whole tone or a semitone
    Drop,
    Clash,
}

fn parse(key: &str) -> Option<(i32, bool)> {
    let number = key.trim_end_matches(['m', 'd']);
    Some((number.parse().ok()?, key.ends_with('d')))
}

/// Going from one key to another on the Open Key wheel, where a step is a fifth
pub fn relate(from: &str, to: &str) -> KeyRelation {
    use KeyRelation::*;
    let (Some((a, major)), Some((b, to_major))) = (parse(from), parse(to)) else { return Clash };
    let steps = (b - a).rem_euclid(12);
    if major == to_major {
        return match steps {
            0 => Same,
            1 | 11 => Neighbour,
            2 => Boost,
            7 => Lift,
            10 | 5 => Drop,
            _ => Clash,
        };
    }
    match steps {
        0 => Neighbour,
        1 | 11 => Mood,
        3 if !major => Mood,
        9 if major => Mood,
        _ => Clash,
    }
}
