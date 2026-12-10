fun fib_dynamic(n: uint) -> uint {
    if n <= 1u { give n; }
    let h = 0u;
    let k = 1u;
    let n = n; // `n` is taken by reference, make a copy of it
    rep n-- > 0u {
        h += k;
        std::swap(h, k);
    }
    h
}

fun fib_recursive(n: uint) -> uint {
    if n <= 1u { give n; }
    or if n == 25u {
        prnt('.');
        prnt();
    }
    fib_recursive(n - 1u)
        + fib_recursive(n - 2u)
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

def \timed($what)
{let start = std::time();
$what
let end = std::time();}

def \printoff()
{prnt(x, "\n\x1b[90mcalculated in ", end - start, "ms\x1b[0m\n")}

prnt("dynamic:\n");
\timed{let x = fib_dynamic(n);}
\printoff;

prnt("recursive:\n");
\timed{let x = fib_recursive(n);}
if n >= 25u { prnt('\n'); }
\printoff;
