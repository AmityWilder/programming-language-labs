mod vec;

// TODO: replace `nevr` with generic
fun min(a: nevr, b: nevr) -> nevr {
    if a < b { a } or { b }
}

// TODO: replace `nevr` with generic
fun max(a: nevr, b: nevr) -> nevr {
    if a < b { b } or { a }
}

fun debug_heap()  { /* language-defined */ }
fun debug_stack() { /* language-defined */ }
fun debug_env()   { /* language-defined */ }

fun starts_with_char(s: text, pat: char) -> bool {
    s[0u] == pat
}

fun starts_with_text(s: text, pat: text) -> bool {
    if szof s < szof pat {
        fals
    } or if szof s == szof pat {
        // leverage more efficient memcmp
        s == pat
    } or {
        // TODO: change this to a `for`-loop once range types exist
        let i = 0u;
        rep i < szof pat {
            if s[i] != pat[i] {
                give fals;
            }
        }
        true
    }
}

fun is_ascii_digit(c: char) -> bool {
    // TODO: update with range patterns
    pick c {
        // while this looks expensive because it's 10 separate cases,
        // they're dense, so it actually compiles to just 1 case
        '0' | '1' | '2' | '3' | '4' | '5' | '6' | '7' | '8' | '9' => { true }
        or { fals }
    }
}

fun is_ascii_whitespace(c: char) -> bool {
    pick c {
        '\t' | '\n' | '\x0C' | '\r' | ' ' => { true }
        or { fals }
    }
}

fun next_pow_2(n: uint) -> uint {
    // isolate the highest significance bit
    let k = !0u ^ (!0u >> 1u); // TODO: make this a `pvt`
    // half it until it's at least `n`
    rep k > n { k >>= 1u; }
    k
}

// TODO: replace `nevr` with generic
fun swap(a: @nevr, b: @nevr) {
    let temp = a;
    a = b;
    b = temp;
}

// Returns the number of milliseconds since unix epoch
fun time() -> uint {
    // language-defined
}
