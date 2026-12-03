let x = 5;

// if well-formed: this will assign `x` with the value of `x` (`5`).
// if ill-formed: this will assign `x` with the ID of `x` (forming a cycle).
x = x;
x = x;
x = x;
x = x;
x = x;

prnt(x); // should print 5