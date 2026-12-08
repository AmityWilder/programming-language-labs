prnt("allocating 3 elements\n");
let arr: @[sint] = new(3u);
arr[0u] = "arr[0u]";
arr[1u] = "arr[1u]";
arr[2u] = "arr[2u]";
//arr[3u] = "arr[3u]"; // expect error: out of bounds
prnt("szof arr: ", szof arr, '\n');

let iter = arr;
for x in iter {
    prnt(x, '\n');
}

prnt("growing +2 (5 total) elements\n");
arr = gro(arr, 2u);
arr[3u] = "arr[3u]";
arr[4u] = "arr[4u]";
//arr[5u] = "arr[5u]"; // expect error: out of bounds
prnt("szof arr: ", szof arr, '\n');

iter = arr;
for x in iter {
    prnt(x, '\n');
}

prnt("reallocating to 2 elements\n");
arr = rsz(arr, 2u);
prnt(arr[1u], '\n');
//prnt(arr[2u]); // expect error: out of bounds
prnt("szof arr: ", szof arr, '\n');

iter = arr;
for x in iter {
    prnt(x, '\n');
}

prnt("deallocating\n");
del(arr);

//// expect error: invalid reference
//let iter = arr;
//for x in iter {
//    prnt(x, '\n');
//}