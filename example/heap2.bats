fun debug_heap() {
    // if these aren't applied, Batscript is leaking std-only overrides outside of stdlib
    prnt("\x1b[90m");
    std::debug_heap();
    prnt("\x1b[0m");
}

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

prnt("numbers:\n");
let iter = numbers;
for x in iter {
    prnt("  ", x, '\n');
}

prnt("fruits:\n");
let iter = fruits;
for x in iter {
    prnt("  ", x, '\n');
}

prnt("colors:\n");
let iter = colors;
for x in iter {
    prnt("  ", x, '\n');
}

debug_heap();

prnt("shrinking numbers\n");
numbers = rsz(numbers, 2u); // should not move, just mark its later elements as available for reuse
debug_heap();

prnt("numbers:\n");
let iter = numbers;
for x in iter {
    prnt("  ", x, '\n');
}

prnt("growing colors\n");
colors = gro(colors, 2u); // should extend the heap without moving
colors[4u] = "blue";
colors[5u] = "indego";
debug_heap();

prnt("colors:\n");
let iter = colors;
for x in iter {
    prnt("  ", x, '\n');
}

prnt("resizing fruits\n");
fruits = rsz(fruits, 6u); // should extend frontward, preferring to snap to the start of a block instead of splitting it
fruits[4u] = "pineapple";
fruits[5u] = "strawberry";
debug_heap();

prnt("fruits:\n");
let iter = fruits;
for x in iter {
    prnt("  ", x, '\n');
}

prnt("deleting numbers\n");
del(numbers);
debug_heap();

prnt("allocating letters\n");
let letters = new(2u); // should fit into slot left from deleting numbers
letters[0u] = "alpha";
letters[1u] = "beta";
debug_heap();

prnt("letters:\n");
let iter = letters;
for x in iter {
    prnt("  ", x, '\n');
}

prnt("allocating noises\n");
let noises = new(2u); // should push to end of heap
noises[0u] = "squeak";
noises[1u] = "chirp";
debug_heap();

prnt("noises:\n");
let iter = noises;
for x in iter {
    prnt("  ", x, '\n');
}

prnt("deleting letters\n");
del(letters);
debug_heap();

prnt("deleting colors\n");
del(colors);
debug_heap();

prnt("deleting fruits\n");
del(fruits); // should merge with both `letters` and `colors`
debug_heap();

prnt("deleting noises\n");
del(noises); // should absolve the entire heap
debug_heap();
