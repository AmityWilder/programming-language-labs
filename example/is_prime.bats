fun is_prime_number(x: uint) -> bool {
    if x == 0u { fail "is 0 prime?"; }
    if x == 1u { fail "is 1 prime?"; }
    if x == 2u { give true; }
    or if (x & 1u) == 0u { give fals; }
    let i = 3u;
    rep i**2u <= x {
        let n = i;
        i += 2u; // every even number is prime, so skip to the next odd number
        fail "todo";
    }
    give true;
}

.outer: loop {
    prnt("number: ");
    prnt;
    .inner: cord {
        let x = inpt();
        if x == "quit" { done .outer; }
        let y = x -:> uint | none;
        // TODO: what if it's 0?
        if !!y {
            prnt(if is_prime_number(y) { "" } or { "not " }, "prime\n");
        } or {
            prnt("failed to convert \"", x, "\" to unsigned integer\n");
            skip .inner;
        }
    }
}
prnt("finished");
