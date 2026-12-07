let x = 5;

fun foo() {
    prnt(x); // expect a STATIC ANALYSIS error; `x` is from an outer layer

    let y = 7;

    fun bar() {
        prnt(y); // REALLY expect a STATIC ANALYSIS error; `y` isn't even arguably in global scope
    }

    bar();
}

foo();
