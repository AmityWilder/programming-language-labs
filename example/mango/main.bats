def \assert($expr $msg) {if !($expr) { fail $msg; }}

// TODO: replace this with a `cat`
let INVALID: byte = 0b;
let WSPACE: byte = 1b;
let COMMENT: byte = 2b;
let IDENT: byte = 3b;
let KEYWORD: byte = 4b;
let NUMBER: byte = 5b;
let STRING: byte = 6b;
let PUNC: byte = 7b;

// A digit character ([0-9])
fun is_num(c: char) -> bool {
    give c >= '0' & c <= '9';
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
    give c == ' ' | c == '\n' | c == '\r' | c == '\t';
}

fun debug_prnt(s: text, color: byte | none, escape_color: byte | none) {
    // HACK: oh no... the `!!` operator can't distinguish "not `none`" from "not `0`"...
    // fortunately `0` happens to have the same effect as `none` here
    // (except in a niche edge case that isn't present)
    if !!color {
        prnt("\x1b[", color, 'm');
    }
    prnt('"');
    for ch in s {
        if ch == '\n' | ch == '\r' | ch == '\t' | ch == '"' {
            if !!escape_color {
                prnt("\x1b[", escape_color, 'm');
            }
            // TODO: replace this with a `pick` statement once they can handle `char`s
            if ch == '\n' {
                prnt("\\n");
            } or if ch == '\t' {
                prnt("\\t");
            } or if ch == '\r' {
                prnt("\\r");
            } or if ch == '"' {
                prnt("\\\"");
            }
            if !!escape_color {
                let x: byte;
                if !!color { x = color; } or { x = 0b; }
                prnt("\x1b[", x, 'm');
            }
        } or {
            prnt(ch);
        }
    }
    prnt('"');
    if !!color {
        prnt("\x1b[0m");
    }
}

prnt("path: ");
prnt; // flush stdout
let path = inpt; // take input from the user
let code: text | fail = read(path); // TODO: handle error
rep !!code { // do while `code` is non-empty
    let first = code++; // iterate `code`, assigning the next character into `first`.
    let kind;
    let lexeme = "" + first;
    \assert{!!first}{"`!!code` should ensure `code++` will have an output"}
    if is_ws(first) {
        kind = WSPACE;
        for ch in code {
            if is_ws(ch) {
                lexeme += ch;
            } or {
                // TODO: seems a bit expensive...
                code = ch + code; // put the character back into `code` to simulate having peeked instead of consumed it
                done;
            }
        }
    } or if first == '/' & code[0u] == '/' { // `code[0u]` peeks the next character because `first` was already popped
        kind = COMMENT;
        for ch in code {
            if ch == '\n' !| ch == '\r' {
                lexeme += ch;
            } or {
                // TODO: seems a bit expensive...
                code = ch + code; // put the character back into `code` to simulate having peeked instead of consumed it
                done; // break out of the `for` loop
            }
        }
    } or if is_numn't_word(first) {
        kind = IDENT;
        for ch in code {
            if is_word(ch) {
                lexeme += ch;
            } or {
                // TODO: seems a bit expensive...
                code = ch + code; // put the character back into `code` to simulate having peeked instead of consumed it
                done; // break out of the `for` loop
            }
        }
        if lexeme == "let" | lexeme == "print" | lexeme == "if" | lexeme == "else" {
            kind = KEYWORD;
        }
    } or if is_num(first) {
        kind = NUMBER;
        for ch in code {
            if is_word(ch) {
                lexeme += ch;
            } or {
                // TODO: seems a bit expensive...
                code = ch + code; // put the character back into `code` to simulate having peeked instead of consumed it
                done; // break out of the `for` loop
            }
        }
    } or if first == '"' {
        kind = STRING;
        for ch in code {
            lexeme += ch;
            if ch == '"' { done; } // break out of the `for` loop
            // no `or` case putting `ch` back in because we want to include the closing-`"` delimiter
        }
    } or if first == ';' | first == '='
        | first == '+' | first == '-' | first == '*' | first == ','
        | first == '!' | first == '|' | first == '&' | first == '^'
        | first == '>' | first == '<' | first == '{' | first == '}'
        | first == '[' | first == ']' | first == '(' | first == ')'
    {
        kind = PUNC;
        // TODO: multi-character punctuation
    } or {
        kind = INVALID;
        // invalid always takes only one character
    }
    let kind_name;
    // TODO: replace this with a `pick` statement
    if kind == INVALID { kind_name = "\x1b[91mInvalid\x1b[0m";       } or // red
    if kind == WSPACE  { kind_name = "\x1b[90mWhitespace\x1b[0m";    } or // gray
    if kind == COMMENT { kind_name = "\x1b[90mComment\x1b[0m";       } or // gray
    if kind == IDENT   { kind_name = "\x1b[96mIdentifier\x1b[0m";    } or // cyan
    if kind == KEYWORD { kind_name = "\x1b[94mKeyword\x1b[0m";       } or // blue
    if kind == NUMBER  { kind_name = "\x1b[92mNumberLiteral\x1b[0m"; } or // green
    if kind == STRING  { kind_name = "\x1b[93mStringLiteral\x1b[0m"; } or // yellow
    if kind == PUNC    { kind_name = "Punctuation";                  }    // default
    prnt(kind_name, "(");
    debug_prnt(lexeme + "", 93b, 95b); // pass in a copy of the lexeme, because text gets taken by reference
    prnt(")\n");
}