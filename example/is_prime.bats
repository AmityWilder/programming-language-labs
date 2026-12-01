// Returns `none` if prime, or the lowest factor if composite
fun is_prime_number(x: uint) -> uint | none {
    give pick x {
        // general case
        // note: `pick` doesn't care about case order; cases will be sorted by analysis
        // so the default case can come first without any issue.
        or n => {
            // trivial case, but can't be represented by a pick pattern
            if (n & 1u) == 0u { give 2u; }
            let i = 3u; // first non-base case
            rep i**2u <= n {
                if n % i == 0u { give i; } // divisble
                i += 2u; // every even number is prime, so skip to the next odd number
            }
            none // didn't early-return
        }

        // trivial cases
        0u => { 0u }
        1u => { fail "is 1 prime?"; }
        2u => { none }
    };
}

.outer: loop {
    prnt("number: "); prnt; // flush stdout without newline
    .inner: cord {
        let input = inpt();
        if input == "quit" { done .outer; }
        let num = input -:> uint | none; // parse the input
        if !!num {
            let factor = is_prime_number(num);
            // separate cases because one of them has an additional `prnt` argument
            if !!factor {
                // a factor exists
                prnt(num, " is composite; it is divisible by ", factor, " and ", num / factor, '\n');
            } or {
                prnt(num, " is prime\n");
            }
        } or {
            let snum = input -:> sint | none; // retry parsing the input, maybe it's negative
            if !(!!snum) {
                prnt("failed to convert \"", input, "\" to an integer; try again\n");
                skip .inner; // bad input, retry
            }
            if !!snum -:> uint | none {
                // if it was positive, `input -:> uint | none` would have succeeded
                fail "unreachable";
            }
            prnt("composite; it is divisible by -1 and ", -snum, "\n");
        }
    }
}
prnt("finished");
