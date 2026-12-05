fun foo(x: text) -> uint | none {
    5u + (x -:> uint | none)?
}

let x = inpt();
prnt(foo(x), '\n');
