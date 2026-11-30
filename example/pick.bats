def \assert_eq($a $b $msg) {{
    let a = $a;
    let b = $b;
    if a != b {
        fail "assertion failed: " + $msg
            + "\n  left: " + a
            + "\n right: " + b;
    } or {
        // debug
        prnt(a, " == ", b, "; passed\n");
    }
}}

// bools
//pick true {
//    true => { prnt("apple\n"); }
//    fals => { prnt("banana\n"); }
//}

// strings
fun text_pick(x: text) -> sint {
    let y;
    pick x + "" {
        "heyo" => { y = 0s; }
        "heya" => { y = 1s; }
        "hey" => { y = 2s; }
        "hello" => { y = 3s; }
        "hi" => { y = 4s; }
        "hi" => { fail "duplicate arms should be visited in the order they are declared"; }
        or _ => { y = 5s; }
    }
    give y;
}
// unit tests
\assert_eq{text_pick("heyo")}{0s}{""}
\assert_eq{text_pick("heya")}{1s}{""}
\assert_eq{text_pick("hey")}{2s}{""}
\assert_eq{text_pick("hello")}{3s}{""}
\assert_eq{text_pick("hi")}{4s}{""}
\assert_eq{text_pick("apple")}{5s}{""}
\assert_eq{text_pick("orange")}{5s}{""}

// adjacent
pick 1s {
    0s => { prnt("apple\n"); }
    1s => { prnt("banana\n"); }
    2s => { prnt("mango\n"); }
    3s => { prnt("pineapple\n"); }
    or _ => { prnt("default\n"); }
}

// adjacent, but out of order and not starting at 0
pick 8s {
    12s => { prnt("apple\n"); }
    10s => { prnt("banana\n"); }
    8s => { prnt("strawberry\n"); }
    11s => { prnt("raspberry\n"); }
    9s => { prnt("pineapple\n"); }
    13s => { prnt("mango\n"); }
    or _ => { prnt("default\n"); }
}

// sparse
pick 4s {
    0s => { prnt("apple\n"); }
    1s => { prnt("banana\n"); }
    2s => { prnt("mango\n"); }
    4s => { prnt("pineapple\n"); }
    or _ => { prnt("default\n"); }
}