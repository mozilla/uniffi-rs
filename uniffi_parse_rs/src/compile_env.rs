/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use syn::{
    parse::{Parse, ParseStream},
    punctuated::Punctuated,
    spanned::Spanned,
    Attribute, Expr, Lit, LitBool, Meta, Token,
};
use target_lexicon::Endianness;

use crate::Triple;

/// Parsed predicate inside `#[cfg(...)]`, `#[cfg_attr(...)]`, `cfg_select!`, or `cfg_if!`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CfgPredicate {
    Bool(bool),
    All(Vec<CfgPredicate>),
    Any(Vec<CfgPredicate>),
    Not(Box<CfgPredicate>),
    Feature(String),
    TargetArch(String),
    TargetOs(String),
    TargetEnv(String),
    TargetVendor(String),
    TargetEndian(String),
    TargetPointerWidth(String),
    /// Any other cfg predicate that `CompileEnv` does not evaluate (always evaluates to `false`).
    Unknown,
}

impl Parse for CfgPredicate {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        if input.peek(LitBool) {
            let lit: LitBool = input.parse()?;
            return Ok(Self::Bool(lit.value));
        }

        let meta: Meta = input.parse()?;
        let path = meta.path();
        if path.is_ident("all") {
            let child_predicates = meta
                .require_list()?
                .parse_args_with(Punctuated::<CfgPredicate, Token![,]>::parse_terminated)?;
            Ok(Self::All(child_predicates.into_iter().collect()))
        } else if path.is_ident("any") {
            let child_predicates = meta
                .require_list()?
                .parse_args_with(Punctuated::<CfgPredicate, Token![,]>::parse_terminated)?;
            Ok(Self::Any(child_predicates.into_iter().collect()))
        } else if path.is_ident("not") {
            let child_predicate: CfgPredicate = meta.require_list()?.parse_args()?;
            Ok(Self::Not(Box::new(child_predicate)))
        } else if path.is_ident("feature") {
            Ok(Self::Feature(parse_meta_str(&meta)?))
        } else if path.is_ident("target_arch") {
            Ok(Self::TargetArch(parse_meta_str(&meta)?))
        } else if path.is_ident("target_os") {
            Ok(Self::TargetOs(parse_meta_str(&meta)?))
        } else if path.is_ident("target_env") {
            Ok(Self::TargetEnv(parse_meta_str(&meta)?))
        } else if path.is_ident("target_vendor") {
            Ok(Self::TargetVendor(parse_meta_str(&meta)?))
        } else if path.is_ident("target_endian") {
            Ok(Self::TargetEndian(parse_meta_str(&meta)?))
        } else if path.is_ident("target_pointer_width") {
            Ok(Self::TargetPointerWidth(parse_meta_str(&meta)?))
        } else {
            Ok(Self::Unknown)
        }
    }
}

/// Compilation environment
///
/// This is use to skip or include items based on conditional compilation
#[derive(Clone)]
pub struct CompileEnv {
    target: Triple,
    features: Vec<String>,
}

impl CompileEnv {
    pub fn new(target: Triple, features: Vec<String>) -> Self {
        Self { target, features }
    }

    #[cfg(test)]
    pub fn new_for_test() -> Self {
        Self {
            target: Triple::unknown(),
            features: vec![],
        }
    }

    pub fn should_parse_module(&self, attrs: &[Attribute]) -> syn::Result<bool> {
        // Use parse_attrs to just evaluate the `cfg` parts and ignore all the attrs.
        self.parse_attrs(attrs).map(|m| m.is_some())
    }

    pub fn should_process_non_uniffi(&self, attrs: &[Attribute]) -> bool {
        matches!(self.parse_attrs(attrs), Ok(Some(_)))
    }

    /// Parse attributes, taking into account the `#[cfg]` and `#[cfg_attr]` logic.
    ///
    /// Returns None if a `#[cfg]` attribute fails to match.
    /// Otherwise, returns the list of `Meta` items left after applying the `#[cfg_attr]` logic.
    pub fn parse_attrs(&self, attrs: &[Attribute]) -> syn::Result<Option<Vec<Meta>>> {
        let mut metas = vec![];
        for a in attrs {
            if a.path().is_ident("cfg") {
                let predicate: CfgPredicate = a.parse_args()?;
                if !self.check(&predicate) {
                    return Ok(None);
                }
            } else if a.path().is_ident("cfg_attr") {
                let (predicate, child_attrs) = a.parse_args_with(parse_cfg_attr)?;
                if !self.check(&predicate) {
                    continue;
                }
                // Note: nested `cfg_attr` (or `cfg`) attributes inside `cfg_attr` are not
                // recursively evaluated; child attributes are returned directly as `Meta` items.
                metas.extend(child_attrs);
            } else {
                metas.push(a.meta.clone());
            }
        }
        Ok(Some(metas))
    }

    pub fn check(&self, predicate: &CfgPredicate) -> bool {
        match predicate {
            CfgPredicate::Bool(value) => *value,
            CfgPredicate::All(predicates) => predicates.iter().all(|child| self.check(child)),
            CfgPredicate::Any(predicates) => predicates.iter().any(|child| self.check(child)),
            CfgPredicate::Not(child) => !self.check(child),
            CfgPredicate::Feature(name) => self.features.contains(name),
            CfgPredicate::TargetArch(arch) => self.target.architecture.to_string() == *arch,
            CfgPredicate::TargetOs(os) => self.target.operating_system.to_string() == *os,
            CfgPredicate::TargetEnv(env) => self.target.environment.to_string() == *env,
            CfgPredicate::TargetVendor(vendor) => self.target.vendor.to_string() == *vendor,
            CfgPredicate::TargetEndian(endian) => matches!(
                (self.target.architecture.endianness(), endian.as_str()),
                (Ok(Endianness::Big), "big") | (Ok(Endianness::Little), "little")
            ),
            CfgPredicate::TargetPointerWidth(width) => match self.target.pointer_width() {
                Ok(p) => p.bits().to_string() == *width,
                Err(_) => false,
            },
            CfgPredicate::Unknown => false,
        }
    }
}

fn parse_cfg_attr(input: ParseStream<'_>) -> syn::Result<(CfgPredicate, Vec<Meta>)> {
    if input.is_empty() {
        return Err(input.error("predicate missing"));
    }
    let predicate: CfgPredicate = input.parse()?;
    if input.is_empty() {
        return Ok((predicate, vec![]));
    }
    let _: Token![,] = input.parse()?;
    let child_attrs = Punctuated::<Meta, Token![,]>::parse_terminated(input)?;
    Ok((predicate, child_attrs.into_iter().collect()))
}

fn parse_meta_str(meta: &Meta) -> syn::Result<String> {
    match &meta.require_name_value()?.value {
        Expr::Lit(e) => match &e.lit {
            Lit::Str(s) => Ok(s.value()),
            l => Err(syn::Error::new(l.span(), "expected string literal")),
        },
        v => Err(syn::Error::new(v.span(), "expected string literal")),
    }
}

#[cfg(test)]
mod tests {
    use syn::ItemStruct;

    use super::*;

    fn eval_cfg(env: &CompileEnv, s: &str) -> syn::Result<bool> {
        let predicate: CfgPredicate = syn::parse_str(s)?;
        Ok(env.check(&predicate))
    }

    #[test]
    fn test_cfg_boolean_literals() {
        let env = CompileEnv::new(Triple::unknown(), vec!["a".into()]);
        assert!(eval_cfg(&env, "true").unwrap());
        assert!(!eval_cfg(&env, "false").unwrap());
        assert!(!eval_cfg(&env, "not(true)").unwrap());
        assert!(eval_cfg(&env, "not(false)").unwrap());
        assert!(eval_cfg(&env, "not(not(true))").unwrap());

        assert!(eval_cfg(&env, "all()").unwrap());
        assert!(!eval_cfg(&env, "any()").unwrap());
        assert!(eval_cfg(&env, r#"all(true, feature = "a")"#).unwrap());
        assert!(!eval_cfg(&env, r#"all(true, feature = "b")"#).unwrap());
        assert!(!eval_cfg(&env, r#"all(false, feature = "a")"#).unwrap());
        assert!(eval_cfg(&env, r#"any(false, feature = "a")"#).unwrap());
        assert!(!eval_cfg(&env, r#"any(false, feature = "b")"#).unwrap());
        assert!(eval_cfg(&env, r#"any(true, feature = "missing")"#).unwrap());
        assert!(eval_cfg(&env, "all(not(false), any(false, true))").unwrap());
        assert!(eval_cfg(&env, "all(true,)").unwrap());
        assert!(!eval_cfg(&env, "any(false,)").unwrap());

        // Raw identifiers are cfg names, not boolean literals.
        assert_eq!(
            syn::parse_str::<CfgPredicate>("r#true").unwrap(),
            CfgPredicate::Unknown
        );
        assert_eq!(
            syn::parse_str::<CfgPredicate>("r#false").unwrap(),
            CfgPredicate::Unknown
        );
        assert!(!eval_cfg(&env, "r#true").unwrap());
        assert!(!eval_cfg(&env, "r#false").unwrap());
    }

    #[test]
    fn test_cfg_predicate_variants() {
        let target: Triple = "x86_64-unknown-linux-gnu".parse().unwrap();
        let env = CompileEnv::new(target, vec!["feat".into()]);

        assert_eq!(
            syn::parse_str::<CfgPredicate>(r#"feature = "feat""#).unwrap(),
            CfgPredicate::Feature("feat".into())
        );
        assert_eq!(
            syn::parse_str::<CfgPredicate>(r#"target_arch = "x86_64""#).unwrap(),
            CfgPredicate::TargetArch("x86_64".into())
        );
        assert_eq!(
            syn::parse_str::<CfgPredicate>(r#"target_os = "linux""#).unwrap(),
            CfgPredicate::TargetOs("linux".into())
        );
        assert_eq!(
            syn::parse_str::<CfgPredicate>(r#"target_env = "gnu""#).unwrap(),
            CfgPredicate::TargetEnv("gnu".into())
        );
        assert_eq!(
            syn::parse_str::<CfgPredicate>(r#"target_vendor = "unknown""#).unwrap(),
            CfgPredicate::TargetVendor("unknown".into())
        );
        assert_eq!(
            syn::parse_str::<CfgPredicate>(r#"target_endian = "little""#).unwrap(),
            CfgPredicate::TargetEndian("little".into())
        );
        assert_eq!(
            syn::parse_str::<CfgPredicate>(r#"target_pointer_width = "64""#).unwrap(),
            CfgPredicate::TargetPointerWidth("64".into())
        );
        assert_eq!(
            syn::parse_str::<CfgPredicate>("test").unwrap(),
            CfgPredicate::Unknown
        );

        assert!(eval_cfg(&env, r#"feature = "feat""#).unwrap());
        assert!(eval_cfg(&env, r#"target_arch = "x86_64""#).unwrap());
        assert!(eval_cfg(&env, r#"target_os = "linux""#).unwrap());
        assert!(eval_cfg(&env, r#"target_env = "gnu""#).unwrap());
        assert!(eval_cfg(&env, r#"target_vendor = "unknown""#).unwrap());
        assert!(eval_cfg(&env, r#"target_endian = "little""#).unwrap());
        assert!(!eval_cfg(&env, r#"target_endian = "big""#).unwrap());
        assert!(eval_cfg(&env, r#"target_pointer_width = "64""#).unwrap());
        assert!(!eval_cfg(&env, "test").unwrap());
    }

    #[test]
    fn test_cfg_invalid_predicates() {
        let env = CompileEnv::new_for_test();
        assert!(eval_cfg(&env, "not(true, false)").is_err());
        assert!(eval_cfg(&env, "not()").is_err());
        assert!(eval_cfg(&env, "all").is_err());
        assert!(eval_cfg(&env, r#"true = "a""#).is_err());
        assert!(eval_cfg(&env, "feature").is_err());
        assert!(eval_cfg(&env, "feature = 123").is_err());
    }

    #[test]
    fn test_parse_attrs_with_bool_literals() {
        let env = CompileEnv::new_for_test();

        let item: ItemStruct = syn::parse_quote! {
            #[cfg(true)]
            #[cfg_attr(false, derive(uniffi::Record))]
            #[cfg_attr(all(true, not(false)), derive(uniffi::Enum), allow(dead_code))]
            #[cfg_attr(false,)]
            struct Foo;
        };
        let metas = env.parse_attrs(&item.attrs).unwrap().unwrap();
        assert_eq!(metas.len(), 2);
        assert!(metas[0].path().is_ident("derive"));
        assert!(metas[1].path().is_ident("allow"));

        let disabled: ItemStruct = syn::parse_quote! {
            #[cfg(true)]
            #[cfg(false)]
            struct Bar;
        };
        assert!(env.parse_attrs(&disabled.attrs).unwrap().is_none());

        let missing_pred: ItemStruct = syn::parse_quote! {
            #[cfg_attr()]
            struct Baz;
        };
        assert!(env.parse_attrs(&missing_pred.attrs).is_err());
    }
}
