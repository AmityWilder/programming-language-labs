def \min_fun($name $type)
{// TODO: make this generic
fun $name(a: $type, b: $type) -> $type { if a < b { a } or { b } }}

def \max_fun($name $type)
{// TODO: make this generic
fun $name(a: $type, b: $type) -> $type { if b < a { a } or { b } }}

\min_fun{min_byte}{byte}
\max_fun{max_byte}{byte}
\min_fun{min_uint}{uint}
\max_fun{max_uint}{uint}
\min_fun{min_sint}{sint}
\max_fun{max_sint}{sint}
\min_fun{min_flpt}{flpt}
\max_fun{max_flpt}{flpt}
\min_fun{min_char}{char}
\max_fun{max_char}{char}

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
        or _ => { fals }
    }
}

fun is_ascii_whitespace(c: char) -> bool {
    pick c {
        '\t' | '\n' | '\x0C' | '\r' | ' ' => { true }
        or _ => { fals }
    }
}
