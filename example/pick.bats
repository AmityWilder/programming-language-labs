def \assert_eq($a $b $msg) {{
    // TODO: stringify `$a` and `$b`
    let a = $a;
    let b = $b;
    if a != b {
        prnt( "\x1b[91massertion `left == right` failed: " + $msg
            + "\n  left: " + a
            + "\n right: " + b + "\x1b[0m\n");
    } or {
        // debug
        prnt("\x1b[92m", a, " == ", b, "; \"", $msg, "\" passed\x1b[0m\n");
    }
}}

// bools
//pick true {
//    true => { prnt("apple\n"); }
//    fals => { prnt("banana\n"); }
//}

// strings
fun text_pick(x: text) -> sint {
    pick x {
        "heyo"  => { give 0s; }
        "heya"  => { give 1s; }
        "hey"   => { give 2s; }
        "hello" => { give 3s; }
        "hello there" => { give 3s; }
        "hi"    => { give 4s; }
        "hi"    => { fail "duplicate arms should be visited in the order they are declared"; }
        or _    => { give 5s; }
        ""      => { give 7s; } // unlike Rust, `or` is not order-dependent
    }
}

\assert_eq{text_pick("heyo")}  {0s}{"text_pick \"heyo\" => 0"}
\assert_eq{text_pick("heya")}  {1s}{"text_pick \"heya\" => 1"}
\assert_eq{text_pick("hey")}   {2s}{"text_pick \"hey\" => 2"}
\assert_eq{text_pick("hello")} {3s}{"text_pick \"hello\" => 3"}
\assert_eq{text_pick("hi")}    {4s}{"text_pick \"hi\" => 4"}
\assert_eq{text_pick("apple")} {5s}{"text_pick \"apple\" => default"}
\assert_eq{text_pick("orange")}{5s}{"text_pick \"orange\" => default"}
\assert_eq{text_pick("")}      {7s}{"text_pick \"\" => 7"}

// adjacent
fun adjacent_pick(x: sint) -> text {
    pick x {
        0s   => { give "apple"; }
        1s   => { give "banana"; }
        2s   => { give "mango"; }
        3s   => { give "pineapple"; }
        or _ => { give "default"; }
    }
}

\assert_eq{adjacent_pick(0s)}{"apple"}     {"adjacent_pick 0 => \"apple\""}
\assert_eq{adjacent_pick(1s)}{"banana"}    {"adjacent_pick 1 => \"banana\""}
\assert_eq{adjacent_pick(2s)}{"mango"}     {"adjacent_pick 2 => \"mango\""}
\assert_eq{adjacent_pick(3s)}{"pineapple"} {"adjacent_pick 3 => \"pineapple\""}
\assert_eq{adjacent_pick(4s)}{"default"}   {"adjacent_pick 4 => default"}
\assert_eq{adjacent_pick(5s)}{"default"}   {"adjacent_pick 5 => default"}

// adjacent, but out of order and not starting at 0
fun unsorted_pick(x: sint) -> text {
    pick x {
         12s => { give "apple"; }
         10s => { give "banana"; }
          8s => { give "strawberry"; }
         11s => { give "raspberry"; }
          9s => { give "pineapple"; }
         13s => { give "mango"; }
        or _ => { give "default"; }
    }
}

\assert_eq{unsorted_pick( 12s)}{"apple"}      { "unsorted_pick 12 => \"apple\""}
\assert_eq{unsorted_pick( 10s)}{"banana"}     { "unsorted_pick 10 => \"banana\""}
\assert_eq{unsorted_pick(  8s)}{"strawberry"} {  "unsorted_pick 8 => \"strawberry\""}
\assert_eq{unsorted_pick( 11s)}{"raspberry"}  { "unsorted_pick 11 => \"raspberry\""}
\assert_eq{unsorted_pick(  9s)}{"pineapple"}  {  "unsorted_pick 9 => \"pineapple\""}
\assert_eq{unsorted_pick( 13s)}{"mango"}      { "unsorted_pick 13 => \"mango\""}
\assert_eq{unsorted_pick( 14s)}{"default"}    { "unsorted_pick 14 => default"}
\assert_eq{unsorted_pick(500s)}{"default"}    {"unsorted_pick 500 => default"}

// sparse
fun sparse_pick(x: sint) -> text {
    pick x {
        0s   => { give "apple"; }
        1s   => { give "banana"; }
        2s   => { give "mango"; }
        4s   => { give "pineapple"; }
        or _ => { give "default"; }
    }
}

\assert_eq{sparse_pick( 0s)}{"apple"}     { "sparse_pick 0 => \"apple\""}
\assert_eq{sparse_pick( 1s)}{"banana"}    { "sparse_pick 1 => \"banana\""}
\assert_eq{sparse_pick( 2s)}{"mango"}     { "sparse_pick 2 => \"mango\""}
\assert_eq{sparse_pick( 4s)}{"pineapple"} { "sparse_pick 4 => \"pineapple\""}
\assert_eq{sparse_pick( 5s)}{"default"}   { "sparse_pick 5 => default"}
\assert_eq{sparse_pick(10s)}{"default"}   {"sparse_pick 10 => default"}
