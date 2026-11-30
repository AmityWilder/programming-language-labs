// TODO: stringify `$a` and `$b`
def \assert_eq($a $b $msg) {{
    let a = $a;
    let b = $b;
    if a != b {
        fail "assertion `left == right` failed: " + $msg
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
    pick x {
        "heyo"  => { give 0s; }
        "heya"  => { give 1s; }
        "hey"   => { give 2s; }
        "hello" => { give 3s; }
        "hi"    => { give 4s; }
        "hi"    => { fail "duplicate arms should be visited in the order they are declared"; }
        or _    => { give 5s; }
    }
}

\assert_eq{text_pick("heyo")}  {0s}{"\"heyo\" => 0"}
\assert_eq{text_pick("heya")}  {1s}{"\"heya\" => 1"}
\assert_eq{text_pick("hey")}   {2s}{"\"hey\" => 2"}
\assert_eq{text_pick("hello")} {3s}{"\"hello\" => 3"}
\assert_eq{text_pick("hi")}    {4s}{"\"hi\" => 4"}
\assert_eq{text_pick("apple")} {5s}{"\"apple\" => default"}
\assert_eq{text_pick("orange")}{5s}{"\"orange\" => default"}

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

\assert_eq{adjacent_pick(0s)}{"apple"}    {"0 => \"apple\""}
\assert_eq{adjacent_pick(1s)}{"banana"}   {"1 => \"banana\""}
\assert_eq{adjacent_pick(2s)}{"mango"}    {"2 => \"mango\""}
\assert_eq{adjacent_pick(3s)}{"pineapple"}{"3 => \"pineapple\""}
\assert_eq{adjacent_pick(4s)}{"default"}  {"4 => default"}
\assert_eq{adjacent_pick(5s)}{"default"}  {"5 => default"}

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

\assert_eq{unsorted_pick( 12s)}{"apple"}      { "12 => \"apple\""}
\assert_eq{unsorted_pick( 10s)}{"banana"}     { "10 => \"banana\""}
\assert_eq{unsorted_pick(  8s)}{"strawberry"} {  "8 => \"strawberry\""}
\assert_eq{unsorted_pick( 11s)}{"raspberry"}  { "11 => \"raspberry\""}
\assert_eq{unsorted_pick(  9s)}{"pineapple"}  {  "9 => \"pineapple\""}
\assert_eq{unsorted_pick( 13s)}{"mango"}      { "13 => \"mango\""}
\assert_eq{unsorted_pick( 14s)}{"default"}    { "14 => default"}
\assert_eq{unsorted_pick(500s)}{"default"}    {"500 => default"}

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

\assert_eq{sparse_pick( 0s)}{"apple"}     { "0 => \"apple\""}
\assert_eq{sparse_pick( 1s)}{"banana"}    { "1 => \"banana\""}
\assert_eq{sparse_pick( 2s)}{"mango"}     { "2 => \"mango\""}
\assert_eq{sparse_pick( 4s)}{"pineapple"} { "4 => \"pineapple\""}
\assert_eq{sparse_pick( 5s)}{"default"}   { "5 => default"}
\assert_eq{sparse_pick(10s)}{"default"}   {"10 => default"}
