// ------ function ------

// Returns `none` if prime, or the lowest factor if composite
fun is_prime_number(x: uint) -> <uint | none> | fail {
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

// ------ tests ------

def \assert_eq($a $b $msg) {
// ==== expanded from `\assert_eq` ====
let a = $a;
let b = $b;
if a != b {
    fail "assertion `left == right` failed: " + $msg
        + "\n  left: " + a
        + "\n right: " + b;
}
// ==== end of `\assert_eq` expansion ====
}// `\assert_eq` definition

def \test($name $def) {
// ==== expanded from `\test` ====
fun $name() {
    dfer(res) {
        // TODO: implement macro stringify operator
        prnt("test ", $name, ": ");
        pick res {
            none => { prnt("\x1b[92mpassed\x1b[0m"); }
            or e => { prnt("\x1b[91mfailed\x1b[0m: ", e); }
        }
        prnt('\n');
    }
    $def
}
$name();
// ==== end of `\test` expansion ====
}// `\test` definition

\test{test_2}{\assert_eq{is_prime_number(2u)}{none}{"2 is a prime number"}}
\test{test_1021}{\assert_eq{is_prime_number(1021u)}{none}{"1021 is a prime number"}}
\test{test_1023}{\assert_eq{is_prime_number(1023u)}{3u}{"1023 is not a prime number"}}
\test{test_9}{\assert_eq{is_prime_number(9u)}{3u}{"9 is not a prime number"}}
\test{test_0}{\assert_eq{is_prime_number(0u)}{0u}{"0 is not a prime number"}}
// can't test signed, float, or string due to type checks; test them through user input

// ------ user input ------

.outer: loop {
    prnt("number: ");
    prnt; // flush stdout without newline
    .inner: cord {
        let input = inpt();
        if input == "quit" { done .outer; }
        let num = input -:> uint | none; // parse the input
        if !!num {
            // "catch" the failure caused by passing 1 to `is_prime_number`
            dfer(e) {
                // extract `fail` case because if there is no failure,
                // the following code will output `none`
                pick e {
                    none => {}
                    or e => { prnt(e); }
                }
            }
            let factor = is_prime_number(num);
            // separate cases because one of them has an additional `prnt` argument
            prnt(num, " is ");
            if !!factor {
                // a factor exists
                prnt(num, " is composite; it is divisible by ", factor, " and ");
                if factor == 0u {
                    prnt("every integer");
                } or {
                    prnt(num / factor);
                }
            } or {
                prnt("prime");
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
            prnt("composite; it is divisible by -1 and ");
            if snum == -9223372036854775807 - 1 {
                fail "todo: negation would fail";
            } or {
                prnt(-snum);
            }
        }
        prnt('\n');
    }
}
prnt("finished");
