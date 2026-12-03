mod apples;

fun is_valid(color: text) -> bool {
    give color == "red" | color == "yellow" | color == "green";
}

let fruit;
cord {
    prnt("name a fruit: ");
    prnt; // flush stdout
    let temp = inpt;
    pick temp {
        "apple" => {
            let color;
            cord {
                prnt("what color? ");
                prnt; // flush stdout
                color = inpt();
                if !is_valid(color) {
                    prnt("I don't know any ", color, " apples\n");
                    skip;
                }
            }
            prnt(color, ' ');
            fruit = "apple";
        }
        "grapefruit" => {
            prnt("try again\n");
            skip;
        }
        or x => { fruit = x; }
    }
}
prnt(fruit, "? yum!\n");
