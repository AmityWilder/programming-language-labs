// Returns `none` if prime, or the lowest factor if composite
fun is_prime_number(x: uint) -> uint | none {
    give pick x {
        0u => { 0u }
        1u => { fail "is 1 prime?"; }
        2u => { none }
        or n => {
            if (n & 1u) == 0u { give 2u; }
            let i = 3u;
            rep i**2u <= n {
                let k = i;
                i += 2u; // every even number is prime, so skip to the next odd number
                if n % k == 0u { give k; }
            }
            none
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
            let factor = is_prime_number(y);
            prnt(y, " is ", "prime\n");
            if !!factor {
                prnt("composite; it is divisible by ", factor);
            } or {
                prnt("prime");
            }
            prnt('\n');
        } or {
            prnt("failed to convert \"", x, "\" to unsigned integer\n");
            skip .inner;
        }
    }
}
prnt("finished");
