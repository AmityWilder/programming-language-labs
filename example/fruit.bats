mod apples;
mod banana;

let fruit = cord {
    prnt("name a fruit: ");
    prnt; // flush stdout
    pick inpt() {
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

        "banana" => {
            let ripeness;
            cord {
                prnt("how ripe? ");
                prnt; // flush stdout
                ripeness = inpt();
                let grade = fruit::banana::grade(ripeness);
                if !!grade {
                    // TODO: update with range types
                    pick grade {
                        -1 => {
                            prnt("you might want to wait\n");
                            skip;
                        }
                        0 | 1 => {
                            prnt(ripeness, ' ');
                            "banana"
                        }
                        2 => {
                            prnt("seems a bit old\n");
                            skip;
                        }
                    }
                } or {
                    prnt("I don't know how ripe a ", ripeness, " banana is\n");
                    skip;
                }
            }
        }

        "grapefruit" => {
            prnt("try again\n");
            skip;
        }

        or x => { x }
    }
};
prnt(fruit, "? yum!\n");
