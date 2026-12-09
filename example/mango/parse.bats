// TODO: replace this with a `cat`
def \invalid {0b}
def \wspace  {1b}
def \comment {2b}
def \ident   {3b}
def \keyword {4b}
def \floword {5b}
def \number  {6b}
def \string  {7b}
def \punc    {8b}

rec Expr {} // TODO: this should be a `sup`, but also it doesnt do anything yet

fun parse(tokens: @[mango::lex::Token]) -> @[Expr] | fail {
    let len = 0u;
    let prgm = std::vec::ctor(0u, len);
    let iter = tokens;
    rep !!iter {
        let expr = ast_expr(iter);
        if !!expr {
            std::vec::push(prgm, len, expr);
        } or {
            pick expr {
                none => { fail "empty program should not have tokens"; }
                or e => { prnt("error: ", e, '\n'); }
            }
        }
    }
    std::vec::shrink_to_fit(prgm, len);
    prgm
}

fun ast_expr(iter: @[mango::lex::Token]) -> @Expr | fail {
    ast_or(iter)
}

// `ast_or -> ast_xor ( "|" ast_xor )*`
fun ast_or(iter: @[mango::lex::Token]) -> @Expr | fail {
    let item = ast_xor(iter)?;
    let slot = new(1u);
    slot[0u] = ast_xor(iter);
    rep iter[0u] == "|" {
        let lex = iter++;
        let kind = iter++;
        let item = ast_xor(iter)?;
        slot = gro(slot, 1u);
        slot[1u] = item;
    }
    slot
}

// `ast_xor -> ast_and ( "^" ast_and )*`
fun ast_xor(iter: @[mango::lex::Token]) -> @Expr | fail {
    fail "todo";
}

// `ast_and -> ast_factor ( "&" ast_factor )*`
fun ast_and(iter: @[mango::lex::Token]) -> @Expr | fail {
    fail "todo";
}

// `ast_factor -> ast_term ( ( "*" | "/" ) ast_term )*`
fun ast_factor(iter: @[mango::lex::Token]) -> @Expr | fail {
    fail "todo";
}

// `ast_term -> ast_unary ( ( "+" | "-" ) ast_unary )*`
fun ast_term(iter: @[mango::lex::Token]) -> @Expr | fail {
    fail "todo";
}

// `ast_unary -> ( "-" | "!" )* ast_unary | ast_primary`
fun ast_unary(iter: @[mango::lex::Token]) -> @Expr | fail {
    fail "todo";
}

// `ast_primary -> ast_group | ast_literal`
fun ast_primary(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    fail "todo";
}

// `ast_group -> "(" ast_expr ")"`
fun ast_group(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    fail "todo";
}

// `ast_literal -> "nil" | "true" | "false" | NUMBER | STRING`
fun ast_literal(iter: @[mango::lex::Token]) -> @Expr | none {
    let lex = iter[0u];
    let kind = iter[1u];
    if pick lex {
        "nil" | "true" | "false" => { true }
        or pick kind {
            \number | \string => { true }
            //or {}
            0b => if true { fals }
            or { /* ... */ }
        }
    } {
        fail "todo";
    } or {
        fail "todo";
    }
}
