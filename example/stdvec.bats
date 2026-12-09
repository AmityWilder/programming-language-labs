let len = 0u;
let vec: @[sint] = std::vec::ctor(0u, len);

std::vec::push(vec, len, 5u);
std::vec::push(vec, len, 3u);
std::vec::push(vec, len, 8u);
std::vec::push(vec, len, 2u);
std::vec::push(vec, len, 9u);

let iter = vec;
prnt("len: ", len, "\ncap: ", szof vec, "\nitems:\n");
for x in iter {
    prnt("  ", x, '\n');
}
prnt("finished\n");

std::vec::dtor(vec);
