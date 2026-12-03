fun is_valid(color: text) -> bool {
    pick color {
        "red" | "yellow" | "green" => { true }
        or _ => { fals }
    }
}
