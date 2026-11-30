mod char_ty;
mod dbg;
mod lex;

// TODO: replace this with a `cat`
let INVALID: byte = 0b;
let WSPACE: byte = 1b;
let COMMENT: byte = 2b;
let IDENT: byte = 3b;
let KEYWORD: byte = 4b;
let NUMBER: byte = 5b;
let STRING: byte = 6b;
let PUNC: byte = 7b;

prnt("path: ");
prnt; // flush stdout
// take input from the user
let path = // inpt;
    // temporary, because I'm tired of typing the exact same path every time
    "example/mango/example/foo.mango"; prnt(path, '\n');
let code: text | fail = read(path); // TODO: handle error
mango::lex::tokenize(code);
prnt("finished\n");
