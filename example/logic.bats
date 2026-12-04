cord {
    prnt("input a number\n");
    let x = inpt() -:> sint | fail; // take user input
    if !!x {
        if x >= 6 & x <= 8 | x == 20 {
            prnt(x, " is either 6, 7, 8, or 20");
        } or {
            prnt("try another number\n");
            skip;
        }
    } or {
        prnt("that's not a number\n");
        skip;
    }
}