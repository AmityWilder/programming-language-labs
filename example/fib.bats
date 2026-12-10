fun fib(n: uint) -> uint {
    if n <= 1u { give n; }
    fib(n - 1u) + fib(n - 2u)
}

let n = cord {
    prnt("n=");
    prnt();
    let s = inpt();
    pick s -:> uint | none {
        none => {
            prnt("invalid number\n");
            redo;
        }
        or x => { x }
    }
};
prnt(fib(n), '\n');
