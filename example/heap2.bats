prnt("allocating numbers, fruits, and colors\n");

let numbers = new(4u);
numbers[0u] = "one";
numbers[1u] = "two";
numbers[2u] = "three";
numbers[3u] = "four";

let fruits = new(4u);
fruits[0u] = "apple";
fruits[1u] = "orange";
fruits[2u] = "banana";
fruits[3u] = "mango";

let colors = new(4u);
colors[0u] = "red";
colors[1u] = "orange";
colors[2u] = "yellow";
colors[3u] = "green";

std::debug_heap();

prnt("shrinking numbers\n");
numbers = rsz(numbers, 2u); // should not move, just mark its later elements as available for reuse
std::debug_heap();

prnt("growing colors\n");
colors = gro(colors, 2u); // should extend the heap without moving
colors[4u] = "blue";
colors[5u] = "indego";
std::debug_heap();

prnt("resizing fruits\n");
fruits = rsz(fruits, 6u); // should extend frontward, preferring to snap to the start of a block instead of splitting it
fruits[4u] = "pineapple";
fruits[5u] = "strawberry";
std::debug_heap();

prnt("deleting numbers\n");
del(numbers);
std::debug_heap();

prnt("allocating letters\n");
let letters = new(2u); // should fit into slot left from deleting numbers
letters[0u] = "alpha";
letters[1u] = "beta";
std::debug_heap();

prnt("allocating noises\n");
let noises = new(2u); // should push to end of heap
noises[0u] = "squeak";
noises[1u] = "chirp";
std::debug_heap();

prnt("deleting letters\n");
del(letters);
std::debug_heap();

prnt("deleting colors\n");
del(colors);
std::debug_heap();

prnt("deleting fruits\n");
del(fruits); // should merge with both `letters` and `colors`
std::debug_heap();

prnt("deleting noises\n");
del(noises); // should absolve the entire heap
std::debug_heap();
