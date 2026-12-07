def \assert($expr $msg) {if !($expr) { fail $msg; }}

// TODO: replace this with a `cat`
// TODO: actually implement `pvt`!!
pvt INVALID: byte = 0b;
pvt WSPACE: byte = 1b;
pvt COMMENT: byte = 2b;
pvt IDENT: byte = 3b;
pvt KEYWORD: byte = 4b;
pvt NUMBER: byte = 5b;
pvt STRING: byte = 6b;
pvt PUNC: byte = 7b;

// TODO: return vector of tokens once allocation is possible
fun tokenize(code: text) {
    rep !!code { // do while `code` is non-empty
        let first = code++; // iterate `code`, assigning the next character into `first`.
        let kind;
        let lexeme = "" + first;
        \assert{!!first}{"`!!code` should ensure `code++` will have an output"}
        if mango::char_ty::is_ws(first) {
            kind = WSPACE;
            for ch in code {
                if mango::char_ty::is_ws(ch) {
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
        } or if mango::char_ty::is_numn't_word(first) {
            kind = IDENT;
            for ch in code {
                if mango::char_ty::is_word(ch) {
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
        } or if mango::char_ty::is_num(first) {
            kind = NUMBER;
            for ch in code {
                if mango::char_ty::is_word(ch) {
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
        if !(!!kind) { fail "should have assigned a kind by this point\n lexeme: " + lexeme; }
        // TODO: replace this with a `pick` statement once comparison with constants is supported
        if kind == INVALID { kind_name = "\x1b[91mInvalid\x1b[0m";       } or // red
        if kind == WSPACE  { kind_name = "\x1b[90mWhitespace\x1b[0m";    } or // gray
        if kind == COMMENT { kind_name = "\x1b[90mComment\x1b[0m";       } or // gray
        if kind == IDENT   { kind_name = "\x1b[96mIdentifier\x1b[0m";    } or // cyan
        if kind == KEYWORD { kind_name = "\x1b[94mKeyword\x1b[0m";       } or // blue
        if kind == NUMBER  { kind_name = "\x1b[92mNumberLiteral\x1b[0m"; } or // green
        if kind == STRING  { kind_name = "\x1b[93mStringLiteral\x1b[0m"; } or // yellow
        if kind == PUNC    { kind_name = "Punctuation";                  }    // default
        prnt(kind_name, "(");
        prnt(mango::dbg::escape_text(lexeme, 93b, 95b));
        prnt(")\n");
        prnt;
    }
}
