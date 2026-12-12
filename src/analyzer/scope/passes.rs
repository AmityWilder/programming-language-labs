use crate::{
    analyzer::{
        scope::{
            hir::{self, UnlinkedPass},
            visitor::{
                self, HirPass, IgnoreItemDcl, IgnoreItemRef, IgnoreLabelDcl, IgnoreLabelRef,
                IgnoreLiteral, IgnoreModDcl, IgnoreScope, IgnoreTypeRef, IgnoreVarDcl,
                IgnoreVarRef, ItemDclVisitor, ItemRefVisitor, LabelDclVisitor, LabelRefVisitor,
                LiteralVisitor, ModDclVisitor, ScopeVisitor, TreeWalk as _, TypeRefVisitor,
                VarDclVisitor, Visitor,
            },
        },
        static_env::{
            ModId,
            scope::{ItemKind, ScopeEnvironment},
            stack::StackEnvironment,
        },
    },
    error::{
        CheckDiagnostics, Diagnostic, DiagnosticCategory::StaticAnalysis, DiagnosticKind, Severity,
        inline::CodeRef,
    },
    lex::{
        symbols::SIGNED_SUFFIX,
        token::{CharLiteral, NumberLiteral, TextLiteral},
    },
    needs_review,
    parse::ast::{self, AstNode as _},
    src_code::{
        map::SourceMap,
        span::{FileId, RelSpan, usize_to_uspan, uspan},
    },
};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct PostDeclModPass;

impl HirPass for PostDeclModPass {
    type ModDcl = hir::LinkedMod;

    type ItemDcl = <hir::UnlinkedPass as HirPass>::ItemDcl;
    type ItemRef = <hir::UnlinkedPass as HirPass>::ItemRef; // TODO: distinguish from var

    type VarDcl = <hir::UnlinkedPass as HirPass>::VarDcl; // TODO: distinguish from item
    type VarRef = <hir::UnlinkedPass as HirPass>::VarRef;

    type TypeRef = <hir::UnlinkedPass as HirPass>::TypeRef;

    type LabelDcl = <hir::UnlinkedPass as HirPass>::LabelDcl;
    type LabelRef = <hir::UnlinkedPass as HirPass>::LabelRef;

    type Literal = <hir::UnlinkedPass as HirPass>::Literal;
}

pub struct DeclModVisitor<'env, 'src, 'err> {
    source: &'src SourceMap,
    env: &'env mut ScopeEnvironment,
    diagnostics: &'err mut Vec<Diagnostic>,
    file: FileId,
    id: ModId,
    mapping: BTreeMap<String, ModId>,
}

impl Visitor<UnlinkedPass> for DeclModVisitor<'_, '_, '_> {
    type Output = PostDeclModPass;
}

impl<'env, 'src, 'err> DeclModVisitor<'env, 'src, 'err> {
    pub const fn new(
        source: &'src SourceMap,
        env: &'env mut ScopeEnvironment,
        diagnostics: &'err mut Vec<Diagnostic>,
        file: FileId,
        id: ModId,
    ) -> Self {
        Self {
            source,
            env,
            diagnostics,
            file,
            id,
            mapping: BTreeMap::new(),
        }
    }

    pub fn mapping(self) -> BTreeMap<String, ModId> {
        self.mapping
    }
}

impl ModDclVisitor<hir::UnlinkedMod> for DeclModVisitor<'_, '_, '_> {
    type Value = hir::LinkedMod;

    fn visit_mod_dcl(&mut self, x: hir::UnlinkedMod) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedMod(decl) = x;
        #[expect(
            clippy::indexing_slicing,
            reason = "AST spans should be valid and file ID should match the AST"
        )]
        let subname = &self.source[self.file][decl.name];
        self.env.decl_submodule(self.id, subname.to_owned(), decl)
            .map(|subid| {
                let existing = self.mapping.insert(subname.to_owned(), subid);
                debug_assert_eq!(
                    existing, None,
                    "mapping should be a subset of env submodules, error should have been produced by decl_submodule"
                );
                hir::LinkedMod { ident: decl.name, id: subid }
            })
            .map_err(|e| {
                use crate::analyzer::static_env::scope::CreateSubmoduleError;
                self.diagnostics.push(Diagnostic::new(
                    decl.span().within_file(self.file),
                    DiagnosticKind::Other {
                        severity: Severity::Error,
                        category: StaticAnalysis,
                        msg: format!("failed to declare submodule: {e:?}"),
                        inline: None,
                        refs: match e {
                            CreateSubmoduleError::DuplicateChild(e) => [
                                CodeRef::new(
                                    Severity::Info,
                                    self
                                        .env
                                        .get_module(e.og)
                                        .expect("should not error if the previous module does not exist")
                                        .decl
                                        .expect("should only error if the other module is a submodule of this current module")
                                        .name.within_file(self.file),
                                    "first instance defined here",
                                ),
                            ].to_vec(),
                        },
                        help: Some(match e {
                            CreateSubmoduleError::DuplicateChild(_) => "try renaming the submodule of this declaration, or delete the declaration if it is a duplicate".to_owned(),
                        }),
                    },
                ));
                CheckDiagnostics
            })
    }
}

// impl<T> IgnoreModDcl<T> for DeclModVisitor<'_, '_, '_> {}
impl<T> IgnoreItemDcl<T> for DeclModVisitor<'_, '_, '_> {}
impl<T> IgnoreItemRef<T> for DeclModVisitor<'_, '_, '_> {}
impl<T> IgnoreVarDcl<T> for DeclModVisitor<'_, '_, '_> {}
impl<T> IgnoreVarRef<T> for DeclModVisitor<'_, '_, '_> {}
impl<T> IgnoreTypeRef<T> for DeclModVisitor<'_, '_, '_> {}
impl<T> IgnoreLabelDcl<T> for DeclModVisitor<'_, '_, '_> {}
impl<T> IgnoreLabelRef<T> for DeclModVisitor<'_, '_, '_> {}
impl<T> IgnoreLiteral<T> for DeclModVisitor<'_, '_, '_> {}
impl IgnoreScope for DeclModVisitor<'_, '_, '_> {}

#[derive(Debug)]
pub struct PostDeclPass;

impl HirPass for PostDeclPass {
    type ModDcl = <PostDeclModPass as HirPass>::ModDcl;

    type ItemDcl = hir::LinkedDecl;
    type ItemRef = <PostDeclModPass as HirPass>::ItemRef; // TODO: distinguish from var

    type VarDcl = hir::LinkedDecl; // TODO: distinguish from item
    type VarRef = <PostDeclModPass as HirPass>::VarRef;

    type TypeRef = <PostDeclModPass as HirPass>::TypeRef;

    type LabelDcl = <PostDeclModPass as HirPass>::LabelDcl;
    type LabelRef = <PostDeclModPass as HirPass>::LabelRef;

    type Literal = <PostDeclModPass as HirPass>::Literal;
}

pub struct DeclVisitor<'env, 'src, 'err> {
    source: &'src SourceMap,
    env: &'env mut ScopeEnvironment,
    diagnostics: &'err mut Vec<Diagnostic>,
    mod_id: ModId,
    file: FileId,
}

impl<'env, 'src, 'err> DeclVisitor<'env, 'src, 'err> {
    pub const fn new(
        source: &'src SourceMap,
        env: &'env mut ScopeEnvironment,
        diagnostics: &'err mut Vec<Diagnostic>,
        mod_id: ModId,
        file: FileId,
    ) -> Self {
        Self {
            source,
            env,
            diagnostics,
            mod_id,
            file,
        }
    }
}

impl Visitor<PostDeclModPass> for DeclVisitor<'_, '_, '_> {
    type Output = PostDeclPass;
}

impl ScopeVisitor for DeclVisitor<'_, '_, '_> {
    fn push_layer(&mut self) {
        self.env[self.mod_id].push_layer();
    }

    fn pop_layer(&mut self) {
        self.env[self.mod_id].pop_layer();
    }

    fn push_scope(&mut self) {
        self.env[self.mod_id].push_scope();
    }

    fn pop_scope(&mut self) {
        self.env[self.mod_id].pop_scope();
    }

    fn clear_scopes(&mut self) {
        self.env[self.mod_id].clear_scopes();
    }
}

impl ItemDclVisitor<hir::UnlinkedDecl> for DeclVisitor<'_, '_, '_> {
    type Value = hir::LinkedDecl;

    fn visit_item_dcl(&mut self, x: hir::UnlinkedDecl) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedDecl { kind, ident } = x;
        let ident = ident.within_file(self.file);
        self
            .env
            .decl_item(self.mod_id, self.source[ident].to_owned(), kind, ident)
            .map(|id| hir::LinkedDecl { ident: ident.rel, id })
            .map_err(|e| {
                self.diagnostics.push(Diagnostic::new(
                    ident,
                    DiagnosticKind::Other {
                        severity: Severity::Error,
                        category: StaticAnalysis,
                        msg: "duplicate item".to_owned()
                        ,
                        inline: None,
                        refs: [CodeRef::new(Severity::Info, self.env
                                .get_decl(e.og)
                                .expect("duplicate item error og should exist")
                                .decl, "first declaration")].to_vec(),
                        help: Some("try renaming the item in this declaration, or remove it if it is a mistake".to_owned()),
                    },
                ));
                CheckDiagnostics
            })
    }
}

impl VarDclVisitor<hir::UnlinkedDecl> for DeclVisitor<'_, '_, '_> {
    type Value = hir::LinkedDecl;

    fn visit_var_dcl(&mut self, x: hir::UnlinkedDecl) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedDecl { kind, ident } = x;
        let ident = ident.within_file(self.file);
        Ok(hir::LinkedDecl {
            ident: ident.rel,
            id: self
                .env
                .decl_var(self.mod_id, self.source[ident].to_owned(), kind, ident),
        })
    }
}

impl<T> IgnoreModDcl<T> for DeclVisitor<'_, '_, '_> {}
// impl<T> IgnoreItemDcl<T> for DeclVisitor<'_, '_, '_, > {}
impl<T> IgnoreItemRef<T> for DeclVisitor<'_, '_, '_> {}
// impl<T> IgnoreVarDcl<T> for DeclVisitor<'_, '_, '_, > {}
impl<T> IgnoreVarRef<T> for DeclVisitor<'_, '_, '_> {}
impl<T> IgnoreTypeRef<T> for DeclVisitor<'_, '_, '_> {}
impl<T> IgnoreLabelDcl<T> for DeclVisitor<'_, '_, '_> {}
impl<T> IgnoreLabelRef<T> for DeclVisitor<'_, '_, '_> {}
impl<T> IgnoreLiteral<T> for DeclVisitor<'_, '_, '_> {}
// impl IgnoreScope for DeclVisitor<'_, '_, '_> {}

#[derive(Debug)]
pub struct PostVarRefPass;

impl HirPass for PostVarRefPass {
    type ModDcl = <PostDeclPass as HirPass>::ModDcl;

    type ItemDcl = <PostDeclPass as HirPass>::ItemDcl;
    type ItemRef = hir::LinkedVar; // TODO: distinguish from var

    type VarDcl = <PostDeclPass as HirPass>::VarDcl; // TODO: distinguish from item
    type VarRef = hir::LinkedVar;

    type TypeRef = hir::LinkedTypename;

    type LabelDcl = hir::LinkedLabel;
    type LabelRef = hir::LinkedLabel;

    type Literal = <PostDeclPass as HirPass>::Literal;
}

/// Also handles labels (decls and references)
pub struct VarRefVisitor<'env, 'src, 'err> {
    source: &'src SourceMap,
    env: &'env mut ScopeEnvironment,
    diagnostics: &'err mut Vec<Diagnostic>,
    mod_id: ModId,
    file: FileId,
}

impl<'env, 'src, 'err> VarRefVisitor<'env, 'src, 'err> {
    pub const fn new(
        source: &'src SourceMap,
        env: &'env mut ScopeEnvironment,
        diagnostics: &'err mut Vec<Diagnostic>,
        mod_id: ModId,
        file: FileId,
    ) -> Self {
        Self {
            source,
            env,
            diagnostics,
            mod_id,
            file,
        }
    }

    fn lookup_mod_path<I: IntoIterator<Item = RelSpan>>(
        &mut self,
        path: I,
    ) -> Result<ModId, CheckDiagnostics> {
        #[cfg(all(debug_assertions, false))]
        self.env.debug_exports();

        let mut path_iter = path.into_iter().map(|span| span.within_file(self.file));
        Ok(if let Some(root) = path_iter.next() {
            let name = &self.source[root];
            #[cfg(all(debug_assertions, false))]
            println!("  looking for library {name}");
            let mut id = self.env.find_library(name).ok_or_else(|| {
                self.diagnostics.push(Diagnostic::new(
                    root,
                    DiagnosticKind::Other {
                        severity: Severity::Error,
                        category: StaticAnalysis,
                        msg: "no library with this name exists in the project".to_owned(),
                        inline: Some("not a library in the project"),
                        refs: Vec::new(),
                        // TODO: this obviously shouldn't be the case forever
                        help: Some("relative module paths are not a feature currently, all module paths must start with a library.\n\
                            the \"main\" program in a Batscript project is considered a library, so paths relative to your project must start with your project name.\n\n\
                            or check if you made a typo in the library name.".to_owned()),
                    },
                ));
                CheckDiagnostics
            })?;
            #[cfg(all(debug_assertions, false))]
            println!("  found {id}");
            let mut prev_name = name;
            for submod in path_iter {
                let name = &self.source[submod];
                #[cfg(all(debug_assertions, false))]
                println!("  looking for submodule {name}");
                id = self.env[id]
                    .find_submodule(&self.source[submod])
                    .ok_or_else(|| {
                        self.diagnostics.push(Diagnostic::new(
                            submod,
                            DiagnosticKind::Other {
                                severity: Severity::Error,
                                category: StaticAnalysis,
                                msg: format!("no submodule with this name exists in {prev_name}"),
                                inline: Some("not a submodule"),
                                refs: Vec::new(),
                                help: Some("check if you made a typo, or if the project structure may have changed".to_owned()),
                            },
                        ));
                        CheckDiagnostics
                    })?;
                #[cfg(all(debug_assertions, false))]
                println!("  found {id} exporting: {:#?}", self.env[id]);
                prev_name = name;
            }
            #[cfg(all(debug_assertions, false))]
            println!("  final module: {id}");
            id
        } else {
            self.mod_id
        })
    }
}

impl Visitor<PostDeclPass> for VarRefVisitor<'_, '_, '_> {
    type Output = PostVarRefPass;

    fn visit_seq_dcl(
        &mut self,
        x: Vec<hir::Expr<PostDeclPass>>,
    ) -> Result<Vec<hir::Expr<Self::Output>>, CheckDiagnostics> {
        // TODO
        x.walk(self)
    }
}

// rebuild scope
impl ScopeVisitor for VarRefVisitor<'_, '_, '_> {
    fn push_layer(&mut self) {
        self.env[self.mod_id].push_layer();
    }

    fn pop_layer(&mut self) {
        self.env[self.mod_id].pop_layer();
    }

    fn push_scope(&mut self) {
        self.env[self.mod_id].push_scope();
    }

    fn pop_scope(&mut self) {
        self.env[self.mod_id].pop_scope();
    }

    fn clear_scopes(&mut self) {
        self.env[self.mod_id].clear_scopes();
    }
}

// needed to rebuild scope visibility, does not actually modify the tree
impl ItemDclVisitor<hir::LinkedDecl> for VarRefVisitor<'_, '_, '_> {
    type Value = hir::LinkedDecl;

    fn visit_item_dcl(&mut self, x: hir::LinkedDecl) -> Result<Self::Value, CheckDiagnostics> {
        let hir::LinkedDecl { ident, id } = x;
        let ident = ident.within_file(self.file);
        if cfg!(debug_assertions) {
            let decl_ident = self.env.get_decl(id).expect(
                "all IDs in the HIR should be valid if there were no errors during the declaration pass",
            ).decl;
            debug_assert_eq!(ident, decl_ident, "should match declaration");
        }
        let name = self.source[ident].to_owned();
        // important: `env.decl_*()` actually produces a new item ID, `env[self.mod_id].decl_*()` only pushes an ID to the scope!
        let res = self.env[self.mod_id].decl_item(name, id);
        debug_assert_eq!(
            res,
            Ok(()),
            "should have errored in declaration pass\n attempted: {id}"
        );
        Ok(x)
    }
}

// needed to rebuild scope visibility, does not actually modify the tree
impl VarDclVisitor<hir::LinkedDecl> for VarRefVisitor<'_, '_, '_> {
    type Value = hir::LinkedDecl;

    fn visit_var_dcl(&mut self, x: hir::LinkedDecl) -> Result<Self::Value, CheckDiagnostics> {
        let hir::LinkedDecl { ident, id } = x;
        let ident = ident.within_file(self.file);
        if cfg!(debug_assertions) {
            let decl_ident = self.env.get_decl(id).expect(
                "all IDs in the HIR should be valid if there were no errors during the declaration pass",
            ).decl;
            debug_assert_eq!(ident, decl_ident, "should match declaration");
        }
        let name = self.source[ident].to_owned();
        // important: `env.decl_*()` actually produces a new item ID, `env[self.mod_id].decl_*()` only pushes an ID to the scope!
        self.env[self.mod_id].decl_var(name, id);
        Ok(x)
    }
}

// TODO: items can be things other than variables!!
impl ItemRefVisitor<hir::UnlinkedVar> for VarRefVisitor<'_, '_, '_> {
    type Value = hir::LinkedVar;

    fn visit_item_ref(&mut self, x: hir::UnlinkedVar) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedVar(ast::Variable { path, ident: span }) = x;
        let mod_id = self.lookup_mod_path(
            path.into_iter()
                .flatten()
                .map(|ast::ModPathPart { ident, sep: _ }| ident),
        )?;
        let ident = span.within_file(self.file);
        let name = &self.source[ident];
        self.env[mod_id]
            .lookup_item(name)
            .map(|id| hir::LinkedVar { span, id })
            .next()
            .ok_or_else(|| {
                self.diagnostics.push(Diagnostic::new(
                    ident,
                    needs_review!(
                        DiagnosticKind::UnknownFun,
                        "does visit_item_ref visit anything other than functions?"
                    ),
                ));
                CheckDiagnostics
            })
    }
}

impl visitor::VarRefVisitor<hir::UnlinkedVar> for VarRefVisitor<'_, '_, '_> {
    type Value = hir::LinkedVar;

    fn visit_var_ref(&mut self, x: hir::UnlinkedVar) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedVar(ast::Variable { path, ident: span }) = x;
        let mod_id = self.lookup_mod_path(
            path.into_iter()
                .flatten()
                .map(|ast::ModPathPart { ident, sep: _ }| ident),
        )?;
        let ident = span.within_file(self.file);
        let name = &self.source[ident];
        let module = &self.env[mod_id];
        module
            .lookup_var(name)
            .next()
            .inspect(|&id| {
                debug_assert!(
                    self.env
                        .get_decl(id)
                        .expect("lookup should return a valid ID")
                        .kind
                        .is_data(),
                    "lookup_var should return a data ID"
                );
            })
            // might be a function
            .or_else(|| {
                self.env[mod_id].lookup_item(name).find(|&id| {
                    let kind = self
                        .env
                        .get_decl(id)
                        .expect("lookup item should return a valid ID")
                        .kind;
                    debug_assert!(!kind.is_data(), "found a data item with lookup_item that wasn't found with lookup_var: {kind:?}");
                    matches!(kind, ItemKind::Fun)
                })
            })
            .map(|id| hir::LinkedVar { span, id })
            .ok_or_else(|| {
                self.diagnostics
                    .push(Diagnostic::new(ident, DiagnosticKind::UnknownVar));
                CheckDiagnostics
            })
    }
}

impl TypeRefVisitor<hir::UnlinkedTypename> for VarRefVisitor<'_, '_, '_> {
    type Value = hir::LinkedTypename;

    fn visit_type_ref(
        &mut self,
        x: hir::UnlinkedTypename,
    ) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedVar(ast::Variable { path, ident }) = x;
        if let Some(path) = path {
            let mod_id = self.lookup_mod_path(
                path.into_iter()
                    .map(|ast::ModPathPart { ident, sep: _ }| ident),
            )?;
            let ident = ident.within_file(self.file);
            let name = &self.source[ident];
            let module = &self.env[mod_id];
            #[cfg(all(debug_assertions, false))]
            module.debug_exports();
            module
                .lookup_item(name)
                .find(|&id| {
                    self.env
                        .get_decl(id)
                        .expect("lookup_item should return a valid ID")
                        .kind
                        .is_type()
                })
                .map(|id| hir::LinkedTypename {
                    ident: ident.rel,
                    id,
                })
                .ok_or_else(|| {
                    self.diagnostics
                        .push(Diagnostic::new(ident, DiagnosticKind::UnknownType));
                    CheckDiagnostics
                })
        } else {
            todo!("`me` type")
        }
    }
}

impl LabelDclVisitor<hir::UnlinkedLabel> for VarRefVisitor<'_, '_, '_> {
    type Value = hir::LinkedLabel;

    fn visit_label_dcl(&mut self, x: hir::UnlinkedLabel) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedLabel(span) = x;
        let span = span.within_file(self.file);
        let name = &self.source[span];
        let (id, res) = self.env.decl_label(self.mod_id, name.to_owned(), span);
        if let Err(e) = res {
            const DOT_LEN: uspan = usize_to_uspan('.'.len_utf8());
            let mut curr = span;
            debug_assert!(curr.start >= DOT_LEN, "label should include a dot");
            curr.start -= DOT_LEN;
            let mut prev = self
                .env
                .get_decl(e.og)
                .expect("should exist if duplicate")
                .decl;
            debug_assert!(prev.start >= DOT_LEN, "label should include a dot");
            prev.start -= DOT_LEN;
            self.diagnostics.push(Diagnostic::new(
                curr,
                DiagnosticKind::Other {
                    severity: Severity::Warning,
                    category: StaticAnalysis,
                    msg: format!("label `{name}` shares a name with an ancestor"),
                    inline: None,
                    refs: [
                        CodeRef::new(
                            Severity::Info,
                            prev,
                            "ancestor with the same name",
                        ),
                    ].to_vec(),
                    help: Some("consider renaming one of the labels to ensure clarity regarding where jumps are intended to go".to_owned()),
                },
            ));
        }
        Ok(hir::LinkedLabel { name: span.rel, id })
    }
}

impl LabelRefVisitor<hir::UnlinkedLabel> for VarRefVisitor<'_, '_, '_> {
    type Value = hir::LinkedLabel;

    fn visit_label_ref(&mut self, x: hir::UnlinkedLabel) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedLabel(span) = x;
        let span = span.within_file(self.file);
        let name = &self.source[span];
        self.env[self.mod_id]
            .lookup_label(name)
            .inspect(|&id| {
                debug_assert!(
                    self.env
                        .get_decl(id)
                        .expect("lookup should return valid ID")
                        .kind
                        .is_label(),
                    "lookup_label should return label ID"
                );
            })
            .map(|id| hir::LinkedLabel { name: span.rel, id })
            .ok_or_else(|| {
                self.diagnostics
                    .push(Diagnostic::new(span, DiagnosticKind::UnknownLabel));
                CheckDiagnostics
            })
    }
}

impl<T> IgnoreModDcl<T> for VarRefVisitor<'_, '_, '_> {}
// impl<T> IgnoreItemDcl<T> for VarRefVisitor<'_, '_, '_, > {}
// impl<T> IgnoreItemRef<T> for VarRefVisitor<'_, '_, '_, > {}
// impl<T> IgnoreVarDcl<T> for VarRefVisitor<'_, '_, '_, > {}
// impl<T> IgnoreVarRef<T> for VarRefVisitor<'_, '_, '_, > {}
// impl<T> IgnoreTypeRef<T> for VarRefVisitor<'_, '_, '_, > {}
// impl<T> IgnoreLabelDcl<T> for VarRefVisitor<'_, '_, '_> {}
// impl<T> IgnoreLabelRef<T> for VarRefVisitor<'_, '_, '_> {}
impl<T> IgnoreLiteral<T> for VarRefVisitor<'_, '_, '_> {}
// impl IgnoreScope for VarRefVisitor<'_, '_, '_> {}

/// Determines the positions of variable IDs relative to the current layer
pub struct StackVisitor<'env, 'src, 'err> {
    source: &'src SourceMap,
    env: &'env mut StackEnvironment,
    diagnostics: &'err mut Vec<Diagnostic>,
    mod_id: ModId,
    file: FileId,
}

impl<'env, 'src, 'err> StackVisitor<'env, 'src, 'err> {
    pub const fn new(
        source: &'src SourceMap,
        env: &'env mut StackEnvironment,
        diagnostics: &'err mut Vec<Diagnostic>,
        mod_id: ModId,
        file: FileId,
    ) -> Self {
        Self {
            source,
            env,
            diagnostics,
            mod_id,
            file,
        }
    }
}

impl Visitor<PostVarRefPass> for StackVisitor<'_, '_, '_> {
    type Output = PostVarRefPass;
}

impl<T> IgnoreModDcl<T> for StackVisitor<'_, '_, '_> {}
impl<T> IgnoreItemDcl<T> for StackVisitor<'_, '_, '_> {}
impl<T> IgnoreItemRef<T> for StackVisitor<'_, '_, '_> {}
// impl<T> IgnoreVarDcl<T> for StackVisitor<'_, '_, '_> {}
impl<T> IgnoreVarRef<T> for StackVisitor<'_, '_, '_> {}
impl<T> IgnoreTypeRef<T> for StackVisitor<'_, '_, '_> {}
impl<T> IgnoreLabelDcl<T> for StackVisitor<'_, '_, '_> {}
impl<T> IgnoreLabelRef<T> for StackVisitor<'_, '_, '_> {}
impl<T> IgnoreLiteral<T> for StackVisitor<'_, '_, '_> {}
// impl IgnoreScope for StackVisitor<'_, '_, '_> {}

impl VarDclVisitor<hir::LinkedDecl> for StackVisitor<'_, '_, '_> {
    type Value = hir::LinkedDecl;

    fn visit_var_dcl(&mut self, x: hir::LinkedDecl) -> Result<Self::Value, CheckDiagnostics> {
        let hir::LinkedDecl { ident: _, id } = x;
        self.env.decl_item(id);
        Ok(x)
    }
}

impl ScopeVisitor for StackVisitor<'_, '_, '_> {
    fn push_layer(&mut self) {
        self.env.push_layer();
    }

    fn pop_layer(&mut self) {
        self.env.pop_layer();
    }

    fn push_scope(&mut self) {}

    fn pop_scope(&mut self) {}

    fn clear_scopes(&mut self) {
        needs_review!((), "should this pop layers?");
    }
}

pub struct LitVisitor<'env, 'src, 'err> {
    source: &'src SourceMap,
    env: &'env mut ScopeEnvironment,
    diagnostics: &'err mut Vec<Diagnostic>,
    mod_id: ModId,
    file: FileId,
}

impl<'env, 'src, 'err> LitVisitor<'env, 'src, 'err> {
    pub const fn new(
        source: &'src SourceMap,
        env: &'env mut ScopeEnvironment,
        diagnostics: &'err mut Vec<Diagnostic>,
        mod_id: ModId,
        file: FileId,
    ) -> Self {
        Self {
            source,
            env,
            diagnostics,
            mod_id,
            file,
        }
    }
}

impl Visitor<PostVarRefPass> for LitVisitor<'_, '_, '_> {
    type Output = hir::FinalPass;
}

impl LiteralVisitor<hir::UnlinkedLiteral> for LitVisitor<'_, '_, '_> {
    type Value = hir::LinkedLiteral;

    fn visit_literal(&mut self, x: hir::UnlinkedLiteral) -> Result<Self::Value, CheckDiagnostics> {
        let hir::UnlinkedLiteral(ast::Literal { kind, span }) = x;
        let span = span.within_file(self.file);
        let lex = &self.source[span];
        let val = match kind {
            ast::LiteralKind::None => hir::LinkedLiteralValue::None,

            ast::LiteralKind::Nevr => hir::LinkedLiteralValue::Nevr,

            ast::LiteralKind::Bool(x) => hir::LinkedLiteralValue::Bool(x),

            ast::LiteralKind::Number(neg) => {
                // TODO: negation for signed numbers
                let literal = lex
                    .parse::<NumberLiteral>()
                    .inspect(|n| {
                        if matches!(n, NumberLiteral::Sint(_, false)) {
                            self.diagnostics.push(Diagnostic::new(
                                span,
                                DiagnosticKind::Other {
                                    severity: Severity::Warning,
                                    category: StaticAnalysis,
                                    msg: "integer literal types are not deduced from usage, unsuffixed integer literals default to `sint`".to_owned(),
                                    inline: Some("potentially unclear signedness"),
                                    refs: Vec::new(),
                                    help: Some(format!("`{lex}` is equivalent to `{lex}{SIGNED_SUFFIX}`")),
                                },
                            ));
                        }
                    })
                    .map_err(|e| {
                        self.diagnostics.push(Diagnostic::new(span, e.into()));
                        CheckDiagnostics
                    })?;
                match literal {
                    NumberLiteral::Byte(_) | NumberLiteral::Uint(_) if let Some(neg) = neg => {
                        self.diagnostics.push(Diagnostic::new(
                            neg.within_file(self.file)
                                .super_union(span)
                                .expect("should be from the same file"),
                            DiagnosticKind::UnsignedNeg,
                        ));
                        return Err(CheckDiagnostics);
                    }

                    NumberLiteral::Byte(x) => hir::LinkedLiteralValue::Byte(x),
                    NumberLiteral::Uint(x) => hir::LinkedLiteralValue::Uint(x),

                    NumberLiteral::Sint(x, _) => {
                        hir::LinkedLiteralValue::Sint(if let Some(neg) = neg {
                            x.checked_neg().ok_or_else(|| {
                                self.diagnostics.push(Diagnostic::new(
                                    neg.within_file(self.file)
                                        .super_union(span)
                                        .expect("should be from the same file"),
                                    DiagnosticKind::InvalidNumLiteral(
                                        crate::error::NumErrorKind::NegOverflow(
                                            crate::error::IntKind::Sint,
                                        ),
                                    ),
                                ));
                                CheckDiagnostics
                            })?
                        } else {
                            x
                        })
                    }
                    NumberLiteral::Flpt(x) => {
                        hir::LinkedLiteralValue::Flpt(if neg.is_some() { -x } else { x })
                    }
                }
            }

            ast::LiteralKind::Char => hir::LinkedLiteralValue::Char(
                lex.parse::<CharLiteral>()
                    .map_err(|e| {
                        self.diagnostics.push(Diagnostic::new(
                            span,
                            e.try_into().expect("should include delimiters"),
                        ));
                        CheckDiagnostics
                    })?
                    .0,
            ),

            ast::LiteralKind::Text => hir::LinkedLiteralValue::Text(
                lex.parse::<TextLiteral>()
                    .map_err(|e| {
                        self.diagnostics.push(Diagnostic::new(
                            span,
                            e.try_into().expect("should include delimiters"),
                        ));
                        CheckDiagnostics
                    })?
                    .0,
            ),

            ast::LiteralKind::Macro => {
                unimplemented!("should not have any macros at this point")
            }
        };
        Ok(hir::LinkedLiteral { span: *span, val })
    }
}

impl<T> IgnoreModDcl<T> for LitVisitor<'_, '_, '_> {}
impl<T> IgnoreItemDcl<T> for LitVisitor<'_, '_, '_> {}
impl<T> IgnoreItemRef<T> for LitVisitor<'_, '_, '_> {}
impl<T> IgnoreVarDcl<T> for LitVisitor<'_, '_, '_> {}
impl<T> IgnoreVarRef<T> for LitVisitor<'_, '_, '_> {}
impl<T> IgnoreTypeRef<T> for LitVisitor<'_, '_, '_> {}
impl<T> IgnoreLabelDcl<T> for LitVisitor<'_, '_, '_> {}
impl<T> IgnoreLabelRef<T> for LitVisitor<'_, '_, '_> {}
// impl<T> IgnoreLiteral<T> for LitVisitor<'_, '_, '_> {}
impl IgnoreScope for LitVisitor<'_, '_, '_> {}
