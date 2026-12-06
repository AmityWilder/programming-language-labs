let arr: @[sint] = new(3u);
arr[0u] = "arr[0u]";
arr[1u] = "arr[1u]";
arr[2u] = "arr[2u]";
//arr[3u] = "arr[3u]"; // expect error: out of bounds

//gro(arr, 2u);
//arr[4u] = "arr[4u]";
//arr[5u] = "arr[5u]"; // expect error: out of bounds

//rsz(arr, 2u);
//prnt(arr[2u]); // expect error: out of bounds

del(arr);
//prnt(arr[0u]); // expect error: invalid reference