// bools
//pick true {
//    true => { prnt("apple\n"); }
//    fals => { prnt("banana\n"); }
//}

// strings
pick "eee" {
    "hello" => { prnt("hi!\n"); }
    "hi" => { prnt("hello!\n"); }
    "hi" => { fail "duplicate arms should be visited in the order they are declared"; }
    or _ => { prnt("default\n"); }
}

// adjacent
pick 1 {
    0 => { prnt("apple\n"); }
    1 => { prnt("banana\n"); }
    2 => { prnt("mango\n"); }
    3 => { prnt("pineapple\n"); }
    or _ => { prnt("default\n"); }
}

// adjacent, but out of order and not starting at 0
pick 8 {
    12 => { prnt("apple\n"); }
    10 => { prnt("banana\n"); }
    8 => { prnt("strawberry\n"); }
    11 => { prnt("raspberry\n"); }
    9 => { prnt("pineapple\n"); }
    13 => { prnt("mango\n"); }
    or _ => { prnt("default\n"); }
}

// sparse
pick 4 {
    0 => { prnt("apple\n"); }
    1 => { prnt("banana\n"); }
    2 => { prnt("mango\n"); }
    4 => { prnt("pineapple\n"); }
    or _ => { prnt("default\n"); }
}