pub fn integer_decoder(s: &str) -> i64 {
    assert!(s.starts_with('i') && s.ends_with('e'));
    s[1..s.len() - 1].parse::<i64>().unwrap()
}
