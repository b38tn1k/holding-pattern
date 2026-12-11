//! Physical-key editing for project and sound names.
const ALPHABET: &[u8] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

pub fn edit(draft: &mut String, position: &mut Option<usize>, code: i32) -> Option<&'static str> {
    let cursor = (*position)?;
    let mut letters: Vec<char> = draft.chars().collect();
    letters.resize(16, ' ');
    match code {
        0 | 1 => {
            let pos = ALPHABET
                .iter()
                .position(|&v| char::from(v) == letters[cursor])
                .unwrap_or(0);
            let delta = if code == 0 { 1 } else { -1 };
            letters[cursor] = char::from(
                ALPHABET[(pos as i32 + delta).rem_euclid(ALPHABET.len() as i32) as usize],
            );
            *draft = letters.into_iter().collect::<String>().trim_end().into();
        }
        2 => *position = Some(cursor.saturating_sub(1)),
        3 => *position = Some((cursor + 1).min(15)),
        4 | 5 | 8 | 11 => *position = None,
        _ => {}
    }
    Some(if position.is_some() {
        "Left/right letter · Up/down edit"
    } else {
        "Name set"
    })
}
