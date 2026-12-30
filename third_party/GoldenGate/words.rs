// apps/notas/src/editor.rs
fn is_word(c: u16) -> bool {
    char::from_u32(c as u32).map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false)
}
fn prev_word(t: &[u16], mut i: i32) -> i32 {
    while i > 0 && !is_word(t[i as usize - 1]) {
        i -= 1;
    }
    while i > 0 && is_word(t[i as usize - 1]) {
        i -= 1;
    }
    i
}
fn next_word(t: &[u16], mut i: i32) -> i32 {
    let n = t.len() as i32;
    while i < n && !is_word(t[i as usize]) {
        i += 1;
    }
    while i < n && is_word(t[i as usize]) {
        i += 1;
    }
    i
}
