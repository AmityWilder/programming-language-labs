fun factorial(n: uint) -> uint {
    if n <= 1u {
        1u
    } or {
        factorial(n - 1u) * n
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
