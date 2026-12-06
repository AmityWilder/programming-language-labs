let arr: @[sint] = new(3u);
arr[0u] = 1;
arr[1u] = 1;
arr[2u] = 1;
arr[3u] = 1; // should be an error

//gro(arr, 2u);
//arr[4u] = 1;
//arr[5u] = 1; // should be an error

//rsz(arr, 2u);
//prnt(arr[2u]); // should be an error

//del(arr);
//prnt(arr); // should be an error