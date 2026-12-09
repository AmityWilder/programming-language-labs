// TODO: replace `nevr` with a generic
fun ctor(capacity: @uint, len: @uint) -> @[nevr] {
    len = 0u;
    new(capacity)
}

// TODO: replace `nevr` with a generic
fun push(buf: @[nevr], len: @uint, value: nevr) {
    if len > szof buf {
        fail "invalid vec length; len: " + len + ", cap: " + szof buf;
    }
    if len == szof buf {
        buf = gro(buf, std::max(std::next_pow_2(len), 1u));
    }
    buf[len++] = value;
}

// TODO: replace `nevr` with a generic
fun pop(buf: @[nevr], len: @uint) -> nevr | none {
    if len > szof buf {
        fail "invalid vec length; len: " + len + ", cap: " + szof buf;
    }
    if len == 0u {
        none
    } or {
        len -= 1u;
        buf[len]
    }
}

// TODO: replace `nevr` with a generic
fun get(buf: @[nevr], len: uint, idx: uint) -> nevr | none {
    if len > szof buf {
        fail "invalid vec length; len: " + len + ", cap: " + szof buf;
    }
    if idx < len {
        buf[idx]
    } or {
        none
    }
}

// TODO: replace `nevr` with a generic
fun rm(buf: @[nevr], len: @uint, idx: uint) -> nevr {
    if len > szof buf {
        fail "invalid vec length; len: " + len + ", cap: " + szof buf;
    }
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

// TODO: replace `nevr` with a generic
fun shrink_to_fit(buf: @[nevr], len: @uint) {
    if len > szof buf {
        fail "invalid vec length; len: " + len + ", cap: " + szof buf;
    }
    buf = rsz(buf, len);
}

fun dtor(buf: @[nevr]) {
    del(buf);
    buf = none; // HACK: this relies on the TEMPORARY dynamic type system
}
