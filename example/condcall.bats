fun foo() { prnt("foo\n"); }
fun bar() { prnt("bar\n"); }
fun baz() { prnt("baz\n"); }

// notice how the callable highlighting transmits to `if`/`or`-bodies
// it also works in `pick` arms!
(if true {
    foo
} or if fals {
    ((((((bar))))))
}  or if fals { {
    let x = 5;
    {{{{
        x;
        bar
    }}}}
}} or pick 0 {
    0 => { foo }
    1 => { bar }
    or => { baz }
})();

// but only if they're being called!
if true {
    foo
} or if fals {
    ((((((bar))))))
}  or if fals { {
    let x = 5;
    {{{{
        x;
        bar
    }}}}
}} or pick 0 {
    0 => { foo }
    1 => { bar }
    or => { baz }
}
