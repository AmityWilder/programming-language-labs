if 5 < 3 {
    prnt("that's bad math\n");
} or if 1 == 0 {
    prnt("that's even worse math\n");
} or {
    prnt("math works\n");
}
prnt('\n');
let i = 0;
rep i < 5 {
    prnt(i++, " ");
}
prnt("\n\n");
let i = 0;
cord {
    dfer { prnt("second\n"); }
    dfer(x) {
        prnt("first");
        if !!x {
            prnt(", and exiting this time");
        }
        prnt('\n');
    }
    prnt(i + "\n");
    if i++ == 0 { skip; }
    true
}
prnt('\n');
let s = "hello"; // cannot call `++` on a string literal, it needs to be a variable
for ch in s {
    prnt(ch, ' ');
}
prnt("\n\nwhat's your favorite color? ");
prnt(); // flush stdout
let opinion = cord {
    pick inpt() {
        "red" => { "hot" }
        "orange" => { "warm" }
        "yellow" => { "bright" }
        "green" => { "natural" }
        "blue" => { "calm" }
        "indigo" => { "deep" }
        "violet" => { "very nice" }
        "purple" => { "my favorite too" }
        or x => {
            prnt("I don't have an opinion on ", x,
                 ", could you try another?\n");
            skip;
        }
    }
};
prnt("that one is ", opinion, '\n');
