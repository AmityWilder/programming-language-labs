fun escape_text(s: text, color: byte | none, escape_color: byte | none) -> text {
    let res = "";
    // HACK: oh no... the `!!` operator can't distinguish "not `none`" from "not `0`"...
    // fortunately `0` happens to have the same effect as `none` here
    // (except in a niche edge case that isn't present)
    if !!color {
        res += "\x1b[" + color + 'm';
    }
    res += '"';
    let len = szof s;
    // TODO: replace this with a for loop once there are is a range type
    let i = 0u;
    rep i < len {
        let ch = s[i++];
        if ch == '\n' | ch == '\r' | ch == '\t' | ch == '"' {
            if !!escape_color {
                res += "\x1b[" + escape_color + 'm';
            }
            // TODO: replace this with a `pick` statement once they can handle `char`s
            if ch == '\n' {
                res += "\\n";
            } or if ch == '\t' {
                res += "\\t";
            } or if ch == '\r' {
                res += "\\r";
            } or if ch == '"' {
                res += "\\\"";
            }
            if !!escape_color {
                let x: byte;
                if !!color { x = color; } or { x = 0b; }
                res += "\x1b[" + x + 'm';
            }
        } or {
            res += ch;
        }
    }
    res += '"';
    if !!color {
        res += "\x1b[0m";
    }
    give res;
}
