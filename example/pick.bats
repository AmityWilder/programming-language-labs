def \assert_eq($a $b $msg) {{
    // TODO: stringify `$a` and `$b`
    let a = $a;
    let b = $b;
    if a == b {
        prnt($msg, ": passed\n");
    } or {
        fail "assertion `left == right` failed: " + $msg
            + "\n  left: " + a
            + "\n right: " + b;
    }
}}

// bools
//pick true {
//    true => { prnt("apple\n"); }
//    fals => { prnt("banana\n"); }
//}

// strings
fun text_pick(x: text) -> sint {
    give pick x {
        "heyo"  => { 0s }
        "heya"  => { 1s }
        "hey"   => { 2s }
        "hello" => { 3s }
        "hi"    => { 4s }
        "hi"    => { fail "duplicate arms should be visited in the order they are declared"; }
        or _    => { 5s }
        ""      => { 7s } // unlike Rust, `or` is not order-dependent
    };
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
    give pick x {
        0s   => { "apple" }
        1s   => { "banana" }
        2s   => { "mango" }
        3s   => { "pineapple" }
        or _ => { "default" }
    };
}

\assert_eq{adjacent_pick(0s)}{"apple"}     {"adjacent_pick 0 => \"apple\""}
\assert_eq{adjacent_pick(1s)}{"banana"}    {"adjacent_pick 1 => \"banana\""}
\assert_eq{adjacent_pick(2s)}{"mango"}     {"adjacent_pick 2 => \"mango\""}
\assert_eq{adjacent_pick(3s)}{"pineapple"} {"adjacent_pick 3 => \"pineapple\""}
\assert_eq{adjacent_pick(4s)}{"default"}   {"adjacent_pick 4 => default"}
\assert_eq{adjacent_pick(5s)}{"default"}   {"adjacent_pick 5 => default"}

// adjacent, but out of order and not starting at 0
fun unsorted_pick(x: sint) -> text {
    give pick x {
         12s => { "apple" }
         10s => { "banana" }
          8s => { "strawberry" }
         11s => { "raspberry" }
          9s => { "pineapple" }
         13s => { "mango" }
        or _ => { "default" }
    };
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
    give pick x {
        0s   => { "apple" }
        1s   => { "banana" }
        2s   => { "mango" }
        4s   => { "pineapple" }
        or _ => { "default" }
    };
}

\assert_eq{sparse_pick( 0s)}{"apple"}     { "sparse_pick 0 => \"apple\""}
\assert_eq{sparse_pick( 1s)}{"banana"}    { "sparse_pick 1 => \"banana\""}
\assert_eq{sparse_pick( 2s)}{"mango"}     { "sparse_pick 2 => \"mango\""}
\assert_eq{sparse_pick( 4s)}{"pineapple"} { "sparse_pick 4 => \"pineapple\""}
\assert_eq{sparse_pick( 5s)}{"default"}   { "sparse_pick 5 => default"}
\assert_eq{sparse_pick(10s)}{"default"}   {"sparse_pick 10 => default"}

// or
fun or_pick(x: sint) -> text {
    give pick x {
        0s | 1s | 2s => { "apple" }
        3s => { "pineapple" }
        or _ => { "default" }
    };
}

\assert_eq{or_pick( 0s)}{"apple"}     { "or_pick 0 => \"apple\""}
\assert_eq{or_pick( 1s)}{"apple"}     { "or_pick 1 => \"apple\""}
\assert_eq{or_pick( 2s)}{"apple"}     { "or_pick 2 => \"apple\""}
\assert_eq{or_pick( 3s)}{"pineapple"} { "or_pick 3 => \"pineapple\""}
\assert_eq{or_pick( 4s)}{"default"}   { "or_pick 4 => default"}
\assert_eq{or_pick(10s)}{"default"}   {"or_pick 10 => default"}
