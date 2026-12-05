fun is_even(n: uint) -> bool {
    if n == 0u { true } or { !is_odd(n - 1u) }
}

fun is_odd(n: uint) -> bool {
    if n == 0u { fals } or { !is_even(n - 1u) }
}

let n = 20u;
prnt(n, " is ", if is_even(20u) { "" } or { " not " }, "even.\n");