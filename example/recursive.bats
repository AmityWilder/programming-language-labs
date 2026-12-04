fun factorial(x: uint) -> uint {
    pick x {
        0 | 1 => { 1 }
        or n => { n * factorial(n - 1) }
    }
}

let input = inpt();
let n = input -:> uint;
prnt(factorial(n), '\n');
