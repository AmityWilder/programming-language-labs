fun is_even(n: uint) -> bool {
    let res = if n == 0u { true } or { is_odd(n - 1u) };
    prnt("is_even(", n, "): ", res, '\n');
    res
}

fun is_odd(n: uint) -> bool {
    let res = if n == 0u { fals } or { is_even(n - 1u) };
    prnt("is_odd(", n, "): ", res, '\n');
    res
}

let n = 11u;
let is_n_even = is_even(n);
prnt(n, " is ", if is_n_even { "" } or { "not " }, "even.\n");