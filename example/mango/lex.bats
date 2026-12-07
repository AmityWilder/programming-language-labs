def \assert($expr $msg) {if !($expr) { fail $msg; }}

// TODO: replace this with a `cat`
def \invalid {0b}
def \wspace  {1b}
def \comment {2b}
def \ident   {3b}
def \keyword {4b}
def \number  {5b}
def \string  {6b}
def \punc    {7b}

rec Token {
    lex: text,
    kind: byte,
}

// TODO: return vector of tokens once allocation is possible
fun tokenize(code: text) -> @[Token] {
    let tokens = new(0u);
    rep !!code { // do while `code` is non-empty
        let first = code++; // iterate `code`, assigning the next character into `first`.
        let kind;
        let lexeme = "" + first;
        \assert{!!first}{"`!!code` should ensure `code++` will have an output"}
        if mango::char_ty::is_ws(first) {
            kind = \wspace;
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
            kind = \comment;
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
            kind = \ident;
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
                kind = \keyword;
            }
        } or if mango::char_ty::is_num(first) {
            kind = \number;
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
            kind = \string;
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
            kind = \punc;
            // TODO: multi-character punctuation
        } or {
            kind = \invalid;
            // invalid always takes only one character
        }
        \assert{!!kind}{"should have assigned a kind by this point\n lexeme: " + lexeme}
        // grow `tokens` by 1 element (1 unit for the text field, 1 unit for the byte field)
        // TODO: once Batscript uses dynamic value sizes, this definitely shouldnt be how `rec`s are allocated
        tokens = gro(tokens, 2u); // TODO: amortize allocations instead of growing linearly
        tokens[szof tokens - 2u] = lexeme; // `lex` field
        tokens[szof tokens - 1u] = kind;   // `kind` field
    }
    tokens // implicitly return `tokens`
}
