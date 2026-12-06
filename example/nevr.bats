// Pay attention to the MIR of this program, it should be missing some code!

prnt("say hello\n");
if inpt == "hello" | nevr {
    prnt("hi\n");
} or {
    nevr;
    prnt("hello\n");
}
if nevr {
    // oh no! how will the program ever stop if this line is reached??
    loop {
        prnt("e");
    }
}
