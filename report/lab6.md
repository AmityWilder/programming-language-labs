# Control Flow

**Note:** Batscript uses different keywords/punctuation for these concepts:

- `while` -> `rep`
- `continue` -> `skip`
- `break` -> `done`
- `else` -> `or`
- `return` -> `give`
- `switch`/`match` -> `pick`
- `||` (logical "or") -> `|` (bitwise and logic use the same operator)
- `&&` (logical "and") -> `&` (bitwise and logic use the same operator)

## `if`/`rep` statements

Working example: [ctrl-flow.bats](../example/ctrl-flow.bats)

Run with `cargo run -- example/ctrl-flow.bats`

Expected output: (`//` comments are not part of the expected output)

```rs
// skips `5 < 3` case, then `1 == 0` case, and executes final `or` case
math works

// `rep` statement prints 0-4
0 1 2 3 4

// `cord` prints `i` (0)
0
// `cord` block ends and executes second `dfer` (`dfer`s execute in FILO order)
first
// `cord` block ends and executes first `dfer`
second
// because `i++ == 0` was true, the conditional `skip` was executed,
// repeating the `cord` and printing the updated `i`
1
// `cord` block ends and executes second `dfer` again.
// this time, the cord reaches the `true` (which is not `none`)
// which exists (`!!`) unlike the `none` output by `skip`.
first, and exiting this time
// `cord` block ends and executes first `dfer` again
second

// `for` loop iterates over each character in "hello\n" and prints them with a space
h e l l o
```

It may then ask for your favorite color, if it likes you.

---

Batscript does not allow an `if` statement to be written without braces.

There is no dangling `else` problem, because `if`/`or` statements require braces. The parser looks ahead one token: if it is `if`, it is part of the `or` case. If it is a `{`, the `or` case has no condition. Anything else is a parse error.

## Desugaring

Batscript has only one true loop construct: `loop`.

- Cord:

  ```rs
  cord {
      body;
      out
  }
  ```

  desugars to

  ```rs
  loop {
      body;
      done out;
  }
  ```

- Rep:

  ```rs
  rep pred {
      body;
  }
  ```

  desugars to:

  ```rs
  loop {
      if !pred {
          done;
      }
      body;
  }
  ```

- For:

  ```rs
  for var in iter {
      body;
  }
  ```

  desugars to:

  ```rs
  loop {
      let var = iter++;
      if !(!!pred) {
          done;
      }
      body;
  }
  ```

  The following support `++`:
  - `uint` - increments by 1 and outputs the previous value. Outputs `none` if it would overflow.
  - `sint` - increments by 1 and outputs the previous value. Outputs `none` if it would overflow.
  - `byte` - increments by 1 and outputs the previous value. Outputs `none` if it would overflow.
  - `char` - increments by 1 and outputs the previous value. Outputs `none` if it would overflow.
  - `text` - pops the first character and outputs it. Outputs `none` if the string is empty.
  - views (not yet constructable) - moves the head forward and outputs the element that was at the previous head. Outputs `none` if the view is empty.

An example of a for loop can be found in the example from part 1.

## Logical Operators

Working example: [logic.bats](../example/logic.bats)

Run with `cargo run -- example/logic.bats`

Expected output: (`//` comments are not part of the expected output)

Given an input of 6-8 or 20:

```
input a number
n is either 6, 7, 8, or 20
```

(replace `n` with your number)

Given an input of any other number (assuming it fits in an `sint`):

```
input a number
try another number
```

Given an input of anything else:

```
input a number
that's not a number
```

## Extra Credit

- `break` is implemented as the `done` keyword. A `done` statement may optionally include the label of a loop it is within to jump out of the ancestor of a nested loop. A `done` statement may also include a value after the label, which will be the implied output of the loop body.

- `continue` is implemented as the `skip` keyword. A `skip` statement may optionally include the label of a loop it is within to jump out of the ancestor of a nested loop.

  When `skip`ping a `cord`, the `skip` keyword forces the `cord` to repeat instead of ending. This is intentional, and gives `cord` a dual-usage for both ditching and retrying.

- `pick` statements work similar to Rust's `match` or C's `switch`. However, they only support literal values as their patterns and block statements as their outputs.
