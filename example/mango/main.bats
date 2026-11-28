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

prnt("path: ");
prnt; // flush stdout
let path = inpt; // take input from the user
let code: text | fail = read(path); // TODO: handle error
rep !!code {
    let first = code++;
    let kind;
    let lexeme = "" + first;
    // assertion
    // TODO: make this a macro once macro locations have better tracing
    if !(!!first) { fail "`!!code` should ensure `code++` will have an output"; }
    if is_ws(first) {
        kind = WSPACE;
        for ch in code {
            if is_ws(ch) {
                lexeme += ch;
            } or {
                // TODO: seems a bit expensive...
                code = ch + code;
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
                code = ch + code;
                done;
            }
        }
    } or if is_numn't_word(first) {
        kind = IDENT;
        for ch in code {
            if is_word(ch) {
                lexeme += ch;
            } or {
                // TODO: seems a bit expensive...
                code = ch + code;
                done;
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
                code = ch + code;
                done;
            }
        }
    } or if first == '"' {
        kind = STRING;
        for ch in code {
            lexeme += ch;
            if ch == '"' { done; }
        }
    } or if first == ';' | first == '='
        | first == '+' | first == '-' | first == '*' | first == ','
        | first == '!' | first == '|' | first == '&' | first == '^'
        | first == '>' | first == '<' | first == '{' | first == '}'
        | first == '[' | first == ']' | first == '(' | first == ')'
    {
        kind = PUNC;
    } or {
        kind = INVALID;
    }
    let kind_name;
    // TODO: replace this with a `pick` statement
    if kind == INVALID { kind_name = "\x1b[91mInvalid\x1b[0m"; } or
    if kind == WSPACE { kind_name = "\x1b[90mWhitespace\x1b[0m"; } or
    if kind == COMMENT { kind_name = "\x1b[90mComment\x1b[0m"; } or
    if kind == IDENT { kind_name = "\x1b[96mIdentifier\x1b[0m"; } or
    if kind == KEYWORD { kind_name = "\x1b[94mKeyword\x1b[0m"; } or
    if kind == NUMBER { kind_name = "\x1b[92mNumberLiteral\x1b[0m"; } or
    if kind == STRING { kind_name = "\x1b[93mStringLiteral\x1b[0m"; } or
    if kind == PUNC { kind_name = "Punctuation"; }
    prnt(kind_name, "(\"");
    let lex = lexeme + ""; // make a copy of the lexeme
    for ch in lex {
        let s: text;
        // escape lexeme content
        // TODO: replace this with a `pick` statement once they can handle chars
        if ch == '\n' { s = "\\n"; }
        or if ch == '\t' { s = "\\t"; }
        or if ch == '\r' { s = "\\r"; }
        or if ch == '"' { s = "\\\""; }
        or { s = ch + ""; } // convert to string
        prnt(s);
    }
    prnt("\")\n");
}