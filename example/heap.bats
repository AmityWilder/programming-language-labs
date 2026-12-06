let arr: @[sint] = new(3u);
arr[0u] = "arr[0u]";
arr[1u] = "arr[1u]";
arr[2u] = "arr[2u]";
//arr[3u] = "arr[3u]"; // expect error: out of bounds

let iter = arr;
for x in iter {
    prnt(x, '\n');
}

gro(arr, 2u);
arr[3u] = "arr[3u]";
arr[4u] = "arr[4u]";
//arr[5u] = "arr[5u]"; // expect error: out of bounds

iter = arr;
for x in iter {
    prnt(x, '\n');
}

rsz(arr, 2u);
prnt(arr[1u]);
//prnt(arr[2u]); // expect error: out of bounds

iter = arr;
for x in iter {
    prnt(x, '\n');
}

del(arr);

// expect error: invalid reference
let iter = arr;
for x in iter {
    prnt(x, '\n');
}