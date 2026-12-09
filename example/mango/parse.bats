rec Expr {} // TODO: this should be a `sup`, but also it doesnt do anything yet

fun parse(tokens: @[mango::lex::Token]) -> @[Expr] | fail {
    let len = 0u;
    let prgm = std::vec::ctor(szof tokens, len);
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

fun ast_expr(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    ast_or(iter)
}

// `ast_or -> ast_xor ( "|" ast_xor )*`
fun ast_or(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    fail "todo";
}

// `ast_xor -> ast_and ( "^" ast_and )*`
fun ast_xor(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    fail "todo";
}

// `ast_and -> ast_factor ( "&" ast_factor )*`
fun ast_and(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    fail "todo";
}

// `ast_factor -> ast_term ( ( "*" | "/" ) ast_term )*`
fun ast_factor(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    fail "todo";
}

// `ast_term -> ast_unary ( ( "+" | "-" ) ast_unary )*`
fun ast_term(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    fail "todo";
}

// `ast_unary -> ( "-" | "!" )* ast_unary | ast_primary`
fun ast_unary(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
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
fun ast_literal(iter: @[mango::lex::Token]) -> <@Expr | fail> | none {
    fail "todo";
}
