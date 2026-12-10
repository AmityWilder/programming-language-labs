mod char_ty;
mod dbg;
mod lex;
mod parse;

// TODO: replace this with a `cat`
def \invalid {0b}
def \wspace  {1b}
def \comment {2b}
def \ident   {3b}
def \keyword {4b}
def \floword {5b}
def \number  {6b}
def \string  {7b}
def \punc    {8b}

prnt("path: ");
prnt(); // flush stdout
// take input from the user
let path = // inpt;
    // temporary, because I'm tired of typing the exact same path every time
    "example/mango/example/foo.mango"; prnt(path, '\n');
let code: text | fail = read(path); // TODO: handle error
let tokens = mango::lex::tokenize(code);

prnt("tokens debug:\n");
let i = 0u;
rep i + 1u < szof tokens {
    let lexeme = tokens[i];
    let kind = tokens[i + 1u];
    let kind_name = pick kind {
        \invalid => { "\x1b[91mInvalid\x1b[0m"       } // red
        \wspace  => { "\x1b[90mWhitespace\x1b[0m"    } // gray
        \comment => { "\x1b[90mComment\x1b[0m"       } // gray
        \ident   => { "\x1b[96mIdentifier\x1b[0m"    } // cyan
        \keyword => { "\x1b[94mKeyword\x1b[0m"       } // blue
        \floword => { "\x1b[95mKeyword\x1b[0m"       } // magenta
        \number  => { "\x1b[92mNumberLiteral\x1b[0m" } // green
        \string  => { "\x1b[93mStringLiteral\x1b[0m" } // yellow
        \punc    => { "Punctuation"                  } // default
        // TODO: this won't be necessary once `cat` is supported
        or x => { fail "unknown variant: " + x; }
    };
    prnt(kind_name, "(");
    prnt(mango::dbg::escape_text(lexeme, 93b, 95b));
    prnt(")\n");
    i += 2u;
}
prnt('\n');

prnt("syntax highlighting:\n");
let i = 0u;
rep i + 1u < szof tokens {
    let lexeme = tokens[i];
    let kind = tokens[i + 1u];
    let color = pick kind {
        \comment => { 90b }
        \invalid => { 91b }
        \number  => { 92b }
        \string  => { 93b }
        \keyword => { 94b }
        \floword => { 95b }
        \ident   => { 96b }
        or { 0b }
    };
    prnt("\x1b[", color, 'm', lexeme);
    i += 2u;
}
prnt("\x1b[0m\n");

//if true {} or pick 0 {
//    or {}
//} or {}

let ast = mango::parse::parse(tokens);

prnt("finished\n");
del(tokens);
