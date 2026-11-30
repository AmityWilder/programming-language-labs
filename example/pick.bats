// bools
//pick true {
//    true => { prnt("apple\n"); }
//    fals => { prnt("banana\n"); }
//}

// strings
let x;
pick "hey" {
    "heyo" => { x ="0"; }
    "heya" => { x = "1"; }
    "hey" => { x = "2"; }
    "hello" => { x = "3"; }
    "hi" => { x = "4"; }
    "hi" => { fail "duplicate arms should be visited in the order they are declared"; }
    or _ => { x = "default"; }
}
prnt("expect \"2\": \"", x, "\"\n");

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