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
    // TODO: update with range/or-patterns
    pick c {
        '0' | '1' | '2' | '3' | '4' | '5' | '6' | '7' | '8' | '9' => { true }
        or _ => { fals }
    }
}

fun is_ascii_whitespace(c: char) -> bool {
    // TODO: update with or-patterns
    pick c {
        '\t' | '\n' | '\x0C' | '\r' | ' ' => { true }
        or _ => { fals }
    }
}
