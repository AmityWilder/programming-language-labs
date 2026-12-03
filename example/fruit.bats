mod apples;

let fruit = cord {
    prnt("name a fruit: ");
    prnt; // flush stdout
    pick inpt {
        "apple" => {
            let color;
            cord {
                prnt("what color? ");
                prnt; // flush stdout
                color = inpt();
                if !fruit::apples::is_valid(color) {
                    prnt("I don't know any ", color, " apples\n");
                    skip;
                }
            }
            prnt(color, ' ');
            "apple"
        }
        "grapefruit" => {
            prnt("try again\n");
            skip;
        }
        or x => { x }
    }
};
prnt(fruit, "? yum!\n");
