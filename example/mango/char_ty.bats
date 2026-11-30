// A digit character ([0-9])
fun is_num(c: char) -> bool {
    give std::is_ascii_digit(c);
}

// A word character, excluding numbers ([a-zA-Z_])
fun is_numn't_word(c: char) -> bool {
    give c >= 'a' & c <= 'z' | c >= 'A' & c <= 'Z' | c == '_';
}

// A word character ([a-zA-Z0-9_])
fun is_word(c: char) -> bool {
    give is_numn't_word(c) | is_num(c);
}

// A whitespace character (\s)
fun is_ws(c: char) -> bool {
    give std::is_ascii_whitespace(c);
}