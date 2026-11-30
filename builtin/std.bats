fun starts_with_char(s: text, pat: char) -> bool {
    give s[0u] == pat;
}

fun starts_with_text(s: text, pat: text) -> bool {
    if szof s < szof pat {
        give fals;
    }
    if szof s == szof pat {
        // leverage more efficient memcmp
        give s == pat;
    }
    // TODO: change this to a `for`-loop once range types exist
    let i = 0u;
    rep i < szof pat {
        if s[i] != pat[i] {
            give fals;
        }
    }
    give true;
}

fun is_ascii_digit(c: char) -> bool {
    // TODO: consider replacing this with `pick` if/when range-patterns are possible
    give c >= '0' & c <= '9';
}

fun is_ascii_whitespace(c: char) -> bool {
    // TODO: consider replacing this with `pick` if/when or-patterns are possible
    give c == '\t' | c == '\n' | c == '\x0C' | c == '\r' | c == ' ';
}
