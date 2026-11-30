// expected stdout:
// 0
// none
// 7
// none
// none
// 5
// none
// tried to divide by zero

fun foo() {
  dfer(x) { prnt(x, '\n'); } // intercepts output, so this prints 0 and returns `none`
  give 0;
}
prnt(foo(), '\n'); // expect "none"

let y = {
  dfer(x) { prnt(x, '\n'); } // intercepts output, so this prints 7 and assigns `y` with `none`
  7; // TODO: this is a really unclear syntax for block expressions
};
prnt(y, '\n'); // expect "none"

loop {
  dfer(x) { prnt(x, '\n'); done; } // intercepts output, but there is no output, so `x` is `none`
  skip;
}

let y = loop {
  dfer(x) { prnt(x, '\n'); } // intercepts output, so this prints 5 and converts the `done 5;` into essentially `done;`
  done 5;
};
prnt(y, '\n'); // expect "none"

{
    dfer(e) { prnt(e, '\n'); } // intercepts output, which in this case is a failure, and... just prints it and outputs `none` in its place?? that's it???
    let x = 5 / 0; // fails
}
