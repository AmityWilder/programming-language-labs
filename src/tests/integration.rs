use crate::{Cli, analyzer::static_env::StaticEnvironment, compile, exec::env::Environment};

macro_rules! integration_test {
    ($file:expr) => {{
        let config = Cli {
            source_paths: vec![std::path::Path::new($file).to_owned()],
            ..Default::default()
        };
        let mut source_map = $crate::source_map_with_stdlib();
        $crate::load_source_paths(&config, &mut source_map);
        let mut diagnostics = Vec::new();
        let mut env = StaticEnvironment::new();
        let res = compile(&Cli::default(), &mut source_map, &mut diagnostics, &mut env);
        (res, diagnostics)
    }};
}

#[test]
fn test_exec() {
    let res = integration_test!("example/exec.bats");
    res.0.map_err(|_| res.1).expect("should compile");
}

#[test]
fn test_fruit() {
    let res = integration_test!("example/fruit.bats");
    res.0.map_err(|_| res.1).expect("should compile");
}

#[test]
fn test_dfer() {
    let res = integration_test!("example/dfer.bats");
    res.0.map_err(|_| res.1).expect("should compile");
}

#[test]
fn test_cond() {
    let res = integration_test!("example/cond.bats");
    res.0.map_err(|_| res.1).expect("should compile");
}

#[test]
fn test_label() {
    let res = integration_test!("example/label.bats");
    res.0.map_err(|_| res.1).expect("should compile");
}

#[test]
fn test_complex() {
    let res = integration_test!("example/complex.bats");
    res.0.map_err(|_| res.1).expect("should compile");
}

#[test]
fn test_preproc() {
    let res = integration_test!("example/preproc.bats");
    res.0.map_err(|_| res.1).expect("should compile");
}

#[test]
fn test_mango() {
    let res = integration_test!("example/mango.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}

#[test]
fn test_pick() {
    let res = integration_test!("example/pick.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}

#[test]
fn test_recursion() {
    let res = integration_test!("example/recursion.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}

#[test]
fn test_move_tests() {
    let res = integration_test!("example/move-tests.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}

#[test]
fn test_heap() {
    let res = integration_test!("example/heap.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}

#[test]
fn test_heap2() {
    let res = integration_test!("example/heap2.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}

#[test]
fn test_dfer_tests() {
    let res = integration_test!("example/dfer-tests.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}

#[test]
fn test_block_scope() {
    let res = integration_test!("example/block-scope.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}

#[test]
fn test_stdvec() {
    let res = integration_test!("example/stdvec.bats");
    let prgm = res.0.map_err(|_| res.1).expect("should compile");
    prgm.exec(&mut Environment::new()).expect("should succeed");
}
