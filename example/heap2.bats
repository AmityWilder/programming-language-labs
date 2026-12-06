let arr1 = new(4u);
let arr2 = new(4u);
let arr3 = new(4u);
arr2[0u] = "apple";
arr3[0u] = "orange";
del(arr1);
arr3 = gro(arr3, 4u); // should extend the heap without moving
arr2 = gro(arr2, 2u); // should extend frontward
arr1 = new(2u);       // should fit into available space in front of arr2
arr1[0u] = "banana";
std::debug_heap();
