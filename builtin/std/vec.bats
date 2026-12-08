// TODO: replace `nevr` with a generic
fun make(capacity: @uint, len: @uint) -> @[nevr] {
    len = 0u;
    new(capacity)
}

// TODO: replace `nevr` with a generic
fun push(buf: @[nevr], len: @uint, value: nevr) {
    if len == szof buf {
        buf = gro(buf, std::max(len, 1u));
    }
    buf[len] = value;
    len += 1u;
}

// TODO: replace `nevr` with a generic
fun pop(buf: @[nevr], len: @uint) -> nevr | none {
    if len == 0u {
        none
    } or {
        len -= 1u;
        buf[len]
    }
}

// TODO: replace `nevr` with a generic
fun get(buf: @[nevr], len: uint, idx: uint) -> nevr | none {
    if idx < len {
        buf[idx]
    } or {
        none
    }
}

// TODO: replace `nevr` with a generic
fun rm(buf: @[nevr], len: @uint, idx: uint) -> nevr {
    if idx < len {
        let removed = buf[idx];
        // `len` can't possibly be 0
        len -= 1u;
        let i = idx;
        rep i < len {
            // `i + 1` will not overflow, because `i + 1` is at most `len`
            buf[i] = buf[i + 1u];
        }
        removed
    } or {
        fail "index out of bounds: len: " + len + ", idx: " + idx;
    }
}

fun drop(buf: @[nevr], len: @uint) {
    len = 0u;
    del(buf);
}
