fun foo() { prnt("foo\n"); }
fun bar() { prnt("bar\n"); }
fun baz() { prnt("baz\n"); }

// currently needed because functions are optimized away if they aren't called *directly*
foo();
bar();
baz();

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
let f = if true {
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
};

// ...directly
//f(); // TODO: variable can't store a function ID yet
