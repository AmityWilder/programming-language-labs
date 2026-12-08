//! Type Intermediate Representation

// TODO: leaving the spans out of the HIR has proven to be a huge mistake.

#![deny(
    clippy::rest_pat_in_fully_bound_structs,
    clippy::rest_pattern_accessible_field,
    unused_variables,
    reason = "need to be aware of when the structure changes"
)]

use crate::{
    analyzer::static_env::{ItemId, LabelId, ModId, VarId},
    error::CheckDiagnostics,
    parse::ast::{self},
    src_code::span::RelSpan,
    types::{byte, flpt, sint, text, uint},
    util::OrAllErrsExt as _,
};
use std::collections::VecDeque;

fn convert_iter<U, A: IntoIterator<Item: Into<U>>, B: FromIterator<U>>(vec: A) -> B {
    vec.into_iter().map(Into::into).collect::<B>()
}

pub trait HirPass: std::fmt::Debug {
    type ModDcl: std::fmt::Debug;

    type ItemDcl: std::fmt::Debug;
    type ItemRef: std::fmt::Debug;

    type VarDcl: std::fmt::Debug;
    type VarRef: std::fmt::Debug;

    type TypeRef: std::fmt::Debug;

    type LabelDcl: std::fmt::Debug;
    type LabelRef: std::fmt::Debug;

    type Literal: std::fmt::Debug;
}

#[derive(Debug)]
pub struct UnlinkedPass;

impl HirPass for UnlinkedPass {
    type ModDcl = RelSpan;

    type ItemDcl = RelSpan;
    type ItemRef = ast::Variable;

    type VarDcl = RelSpan;
    type VarRef = ast::Variable;

    type TypeRef = ast::Variable;

    type LabelDcl = ast::Label;
    type LabelRef = ast::Label;

    type Literal = ast::LiteralKind;
}

#[derive(Debug)]
pub struct FinalPass;

impl HirPass for FinalPass {
    type ModDcl = ModId;

    type ItemDcl = ItemId;
    type ItemRef = ItemId;

    type VarDcl = VarId;
    type VarRef = VarId;

    type TypeRef = ItemId;

    type LabelDcl = LabelId;
    type LabelRef = LabelId;

    type Literal = LinkedLiteralValue;
}

pub trait ModDclVisitor<T> {
    type Value;

    fn visit_mod_dcl(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreModDcl<T> {}

impl<T: IgnoreModDcl<U>, U> ModDclVisitor<U> for T {
    type Value = U;

    fn visit_mod_dcl(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait ModRefVisitor<T> {
    type Value;

    fn visit_mod_ref(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreModRef<T> {}

impl<T: IgnoreModRef<U>, U> ModRefVisitor<U> for T {
    type Value = U;

    fn visit_mod_ref(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait ItemDclVisitor<T> {
    type Value;

    fn visit_item_dcl(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreItemDcl<T> {}

impl<T: IgnoreItemDcl<U>, U> ItemDclVisitor<U> for T {
    type Value = U;

    fn visit_item_dcl(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait ItemRefVisitor<T> {
    type Value;

    fn visit_item_ref(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreItemRef<T> {}

impl<T: IgnoreItemRef<U>, U> ItemRefVisitor<U> for T {
    type Value = U;

    fn visit_item_ref(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait VarDclVisitor<T> {
    type Value;

    fn visit_var_dcl(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreVarDcl<T> {}

impl<T: IgnoreVarDcl<U>, U> VarDclVisitor<U> for T {
    type Value = U;

    fn visit_var_dcl(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait VarRefVisitor<T> {
    type Value;

    fn visit_var_ref(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreVarRef<T> {}

impl<T: IgnoreVarRef<U>, U> VarRefVisitor<U> for T {
    type Value = U;

    fn visit_var_ref(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait TypeRefVisitor<T> {
    type Value;

    fn visit_type_ref(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreTypeRef<T> {}

impl<T: IgnoreTypeRef<U>, U> TypeRefVisitor<U> for T {
    type Value = U;

    fn visit_type_ref(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait LabelDclVisitor<T> {
    type Value;

    fn visit_label_dcl(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreLabelDcl<T> {}

impl<T: IgnoreLabelDcl<U>, U> LabelDclVisitor<U> for T {
    type Value = U;

    fn visit_label_dcl(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait LabelRefVisitor<T> {
    type Value;

    fn visit_label_ref(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreLabelRef<T> {}

impl<T: IgnoreLabelRef<U>, U> LabelRefVisitor<U> for T {
    type Value = U;

    fn visit_label_ref(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait LiteralVisitor<T> {
    type Value;

    fn visit_literal(&mut self, x: T) -> Result<Self::Value, CheckDiagnostics>;
}

/// Marker trait
pub trait IgnoreLiteral<T> {}

impl<T: IgnoreLiteral<U>, U> LiteralVisitor<U> for T {
    type Value = U;

    fn visit_literal(&mut self, x: U) -> Result<Self::Value, CheckDiagnostics> {
        Ok(x)
    }
}

pub trait ScopeVisitor {
    fn push_layer(&mut self);

    /// Popping a layer should also pop all scopes within that layer, so calling `pop_scope` is unnecessary.
    fn pop_layer(&mut self);

    fn push_scope(&mut self);

    fn pop_scope(&mut self);

    /// Clears the scope tree in the current module, for a fresh rebuild.
    /// Called before the first node is walked.
    fn clear_scopes(&mut self);
}

pub trait IgnoreScope {}

impl<T: IgnoreScope> ScopeVisitor for T {
    fn push_layer(&mut self) {}
    fn pop_layer(&mut self) {}
    fn push_scope(&mut self) {}
    fn pop_scope(&mut self) {}
    fn clear_scopes(&mut self) {}
}

pub trait Visitor<S: HirPass>:
    ScopeVisitor
    + ModDclVisitor<S::ModDcl>
    + ItemDclVisitor<S::ItemDcl>
    + ItemRefVisitor<S::ItemRef>
    + VarDclVisitor<S::VarDcl>
    + VarRefVisitor<S::VarRef>
    + TypeRefVisitor<S::TypeRef>
    + LabelDclVisitor<S::LabelDcl>
    + LabelRefVisitor<S::LabelRef>
    + LiteralVisitor<S::Literal>
{
    type Output: HirPass<
            ModDcl = <Self as ModDclVisitor<S::ModDcl>>::Value,
            ItemDcl = <Self as ItemDclVisitor<S::ItemDcl>>::Value,
            ItemRef = <Self as ItemRefVisitor<S::ItemRef>>::Value,
            VarDcl = <Self as VarDclVisitor<S::VarDcl>>::Value,
            VarRef = <Self as VarRefVisitor<S::VarRef>>::Value,
            TypeRef = <Self as TypeRefVisitor<S::TypeRef>>::Value,
            LabelDcl = <Self as LabelDclVisitor<S::LabelDcl>>::Value,
            LabelRef = <Self as LabelRefVisitor<S::LabelRef>>::Value,
            Literal = <Self as LiteralVisitor<S::Literal>>::Value,
        >;

    fn visit_seq_dcl(
        &mut self,
        x: Vec<ast::Expr<S>>,
    ) -> Result<Vec<ast::Expr<Self::Output>>, CheckDiagnostics> {
        x.walk(self)
    }
}

pub trait TreeWalk<V, S>
where
    S: HirPass,
    V: ?Sized + Visitor<S>,
{
    type Output;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics>;
}

impl<V, S: HirPass, T> TreeWalk<V, S> for Box<T>
where
    V: ?Sized + Visitor<S>,
    T: TreeWalk<V, S>,
{
    type Output = Box<T::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        (*self).walk(visitor).map(Box::new)
    }
}

impl<V, S: HirPass, T> TreeWalk<V, S> for Option<T>
where
    V: ?Sized + Visitor<S>,
    T: TreeWalk<V, S>,
{
    type Output = Option<T::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        self.map(|x| x.walk(visitor)).transpose()
    }
}

impl<V, S: HirPass, T> TreeWalk<V, S> for Vec<T>
where
    V: ?Sized + Visitor<S>,
    T: TreeWalk<V, S>,
{
    type Output = Vec<T::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        self.into_iter()
            .map(|x| x.walk(visitor))
            .collect_or_acc_errs()
    }
}

impl<V, S: HirPass, T> TreeWalk<V, S> for VecDeque<T>
where
    V: ?Sized + Visitor<S>,
    T: TreeWalk<V, S>,
{
    type Output = VecDeque<T::Output>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        self.into_iter()
            .map(|x| x.walk(visitor))
            .collect_or_acc_errs()
    }
}

impl<V, S: HirPass, T> TreeWalk<V, S> for Box<[T]>
where
    V: ?Sized + Visitor<S>,
    T: TreeWalk<V, S>,
{
    type Output = Box<[T::Output]>;

    fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
        self.into_iter()
            .map(|x| x.walk(visitor))
            .collect_or_acc_errs()
            .map(Vec::into_boxed_slice)
    }
}

macro_rules! Walkable {
    derive() {
        $(#[$m:meta])*
        $vis:vis struct $Type:ident<$S:ident: HirPass>(
            $(#[$fm:meta])*
            $fvis:vis $Field:ty
        $(,)?);
    } => {
        impl<V, S: HirPass> TreeWalk<V, S> for $Type<S>
        where
            V: ?Sized + Visitor<S>,
        {
            type Output = $Type<V::Output>;

            fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
                self.0.walk(visitor).map($Type)
            }
        }
    };

    derive() {
        $(#[$m:meta])*
        $vis:vis struct $Type:ident<$S:ident: HirPass> {$(
            $(#[$fm:meta])*
            $fvis:vis $field:ident: $Field:ty
        ),* $(,)?}
    } => {
        impl<V, S: HirPass> TreeWalk<V, S> for $Type<S>
        where
            V: ?Sized + Visitor<S>,
        {
            type Output = $Type<V::Output>;

            fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
                let Self { $($field),* } = self;
                $(let $field = $field.walk(visitor);)*
                Ok($Type { $($field: $field?),* })
            }
        }
    };

    derive() {
        $(#[$m:meta])*
        $vis:vis enum $Type:ident<$S:ident: HirPass> {$(
            $(#[$vm:meta])*
            $Variant:ident(
                $(#[$fm:meta])*
                $Field:ty
            $(,)?)
        ),* $(,)?}
    }=> {
        impl<V, S: HirPass> TreeWalk<V, S> for $Type<S>
        where
            V: ?Sized + Visitor<S>,
        {
            type Output = $Type<V::Output>;

            fn walk(self, visitor: &mut V) -> Result<Self::Output, CheckDiagnostics> {
                match self {
                    $(Self::$Variant(x) => x.walk(visitor).map($Type::$Variant)),*
                }
            }
        }
    };

    derive() {
        $(#[$m:meta])*
        $vis:vis struct $Type:ident($($rest:tt)*);
    } => {
        impl<V, S: HirPass> TreeWalk<V, S> for $Type
        where
            V: ?Sized + Visitor<S>,
        {
            type Output = Self;

            fn walk(self, _: &mut V) -> Result<Self::Output, CheckDiagnostics> {
                Ok(self)
            }
        }
    };

    derive() {
        $(#[$m:meta])*
        $vis:vis struct $Type:ident {$($rest:tt)*}
    } => {
        impl<V, S: HirPass> TreeWalk<V, S> for $Type
        where
            V: ?Sized + Visitor<S>,
        {
            type Output = Self;

            fn walk(self, _: &mut V) -> Result<Self::Output, CheckDiagnostics> {
                Ok(self)
            }
        }
    };

    derive() {
        $(#[$m:meta])*
        $vis:vis enum $Type:ident {$($rest:tt)*}
    } => {
        impl<V, S: HirPass> TreeWalk<V, S> for $Type
        where
            V: ?Sized + Visitor<S>,
        {
            type Output = Self;

            fn walk(self, _: &mut V) -> Result<Self::Output, CheckDiagnostics> {
                Ok(self)
            }
        }
    };
}
pub(crate) use Walkable;

#[derive(Debug, Clone, PartialEq, PartialOrd, Default)]
pub enum LinkedLiteralValue {
    #[default]
    None,
    Nevr,
    Bool(bool),
    Byte(byte),
    Uint(uint),
    Sint(sint),
    Flpt(flpt),
    Char(char),
    Text(text),
}
