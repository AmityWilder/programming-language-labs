fun grade(ripe: text) -> sint | none {
    pick ripe {
        "green"  => { -1 }
        "yellow" => {  0 }
        "spotty" => {  1 }
        "brown"  => {  2 }
        or _ => { none }
    }
}
