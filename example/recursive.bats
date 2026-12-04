fun factorial(x: uint) -> uint {
    pick x {
        0u | 1u => { 1u }
        or n => { n * factorial(n - 1u) }
    }
}

prnt("input a number: ");
cord {
    prnt;
    let input = inpt();
    let n = input -:> uint | none;
    if !!n {
        prnt(n, "! = ", factorial(n), '\n');
    } or {
        prnt("not a valid uint, try again: ");
        skip;
    }
}
