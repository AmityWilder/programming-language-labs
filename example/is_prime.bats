fun is_prime_number(x: uint) -> bool {
    give pick x {
        0u => { fals }
        1u => { fail "is 1 prime?"; }
        2u => { true }
        or _ => {
            if (x & 1u) == 0u { give fals; }
            let i = 3u;
            rep i**2u <= x {
                let n = i;
                i += 2u; // every even number is prime, so skip to the next odd number
                if x % i == 0u { give fals; }
            }
            true
        }
    };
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
            prnt(y, " is ", if is_prime_number(y) { "" } or { "not " }, "prime\n");
        } or {
            prnt("failed to convert \"", x, "\" to unsigned integer\n");
            skip .inner;
        }
    }
}
prnt("finished");
