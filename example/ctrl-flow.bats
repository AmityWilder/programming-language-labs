if 5s < 3s {
    prnt("that's bad math\n");
} or if 1s == 0s {
    prnt("that's even worse math\n");
} or {
    prnt("math works\n");
}
prnt('\n');
let i = 0s;
rep i < 5s {
    prnt(i++, " ");
}
prnt("\n\n");
let i = 0s;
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
    if i++ == 0s { skip; }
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
        "yellow" | "cyan" => { "bright" }
        "green" => { "natural" }
        "blue" => { "calm" }
        "indigo" => { "deep" }
        //"violet" => { "very nice" }
        "violet" | "purple" => { "my favorite too" }
        "\u{0164}" => { "aa" }
        "\u{0166}" => { "bb" }
        or x => {
            prnt("I don't have an opinion on ", x,
                 ", could you try another?\n");
            skip;
        }
    }
};
prnt("that one is ", opinion, '\n');
