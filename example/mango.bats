mod char_ty;
mod dbg;
mod lex;

prnt("path: ");
prnt; // flush stdout
// take input from the user
let path = // inpt;
    // temporary, because I'm tired of typing the exact same path every time
    "example/mango/example/foo.mango"; prnt(path, '\n');
let code: text | fail = read(path); // TODO: handle error
mango::lex::tokenize(code);
prnt("finished\n");
