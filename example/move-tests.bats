let x = 5;

// if well-formed: this will do nothing.
// if ill-formed: this will move `x` into nothing and replace it with `none`.
x;

prnt("test 0 `x;`: expected: 5; actual: ", x, '\n');

let x = 5;

// if well-formed: this will assign `x` with the value of `x` (`5`).
// if ill-formed: this will assign `x` with the ID of `x` (forming a cycle).
x = x;

prnt("test 1 `x = x`: expected: 5; actual: ", x, '\n');

let x = 5;

// if well-formed: this will copy the value of `x` into `y`.
// if ill-formed: this will move the value of `x` into `y`, replacing `x` with `none`.
let y = x;

prnt("test 2: `y = x`: expected: 5; actual: ", x, '\n');

let x = 5;
let y = 2;

y += x;

prnt("test 3: `y += x` expected: 5; actual: ", x, '\n');
