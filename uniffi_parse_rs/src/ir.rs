/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/. */

use std::collections::{BTreeSet, HashMap, HashSet};

use camino::Utf8Path;
use quote::format_ident;
use syn::{ext::IdentExt, Ident, Path};
use uniffi_meta::{Metadata, MetadataGroup};

use crate::{
    cfg_select::resolve_cfg_select_macros,
    items::resolve_simple_items,
    macros::resolve_uniffi_macros,
    paths::LookupCache,
    remote_types::resolve_remote_items,
    trait_impls::{remote_from_impl_metadata, resolve_trait_items},
    CompileEnv, Error,
    ErrorKind::*,
    Item, MetadataGroupMap, Module, RPath, Result,
};

/// Intermediate representation of the interface
///
/// The first parsing step converts `syn` types and stores them here.
/// The main goal is to parse enough of `syn` to resolve `syn::Type` into `uniffi_meta::Type`.
#[derive(Default)]
pub struct Ir {
    pub crate_roots: HashMap<Ident, CrateRoot>,
    /// Maps `(crate_name, original_path)` to the path of a remote type
    ///
    /// `original_path` is the path of the item that the remote type was declared for.
    /// Each crate has its own entries, since more than one crate can declare a remote type for
    /// the same item.
    pub remote_type_paths: HashMap<(String, String), Path>,
    /// Paths of non-UniFFI items that implement `From<UnexpectedUniFFICallbackError>`
    ///
    /// The impl is for the remote types that other crates declare for the item.
    pub remote_from_impls: HashSet<String>,
    /// Crates that we haven't parsed, but that we need to resolve paths
    pub unparsed_crates: BTreeSet<String>,
}

pub struct CrateRoot {
    /// Root module, represented as an `Item::Module`.
    ///
    /// This is an `Item::Module` because of `RPath`.
    /// That type wants to store a `Vec<&Item>` for each component of the path.
    module: Item,
    pub compile_env: CompileEnv,
    /// Was this crate only parsed to resolve paths to the items that remote types are declared for?
    pub remote: bool,
}

impl Ir {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a new crate to the IR
    pub fn add_crate_root(
        &mut self,
        crate_name: &str,
        file_path: &Utf8Path,
        compile_env: CompileEnv,
    ) -> Result<()> {
        self._add_crate_root(crate_name, file_path, compile_env, false)
    }

    /// Add a crate that a remote type is declared for
    ///
    /// We parse these crates so that we can resolve paths to their items.
    /// They don't get any metadata of their own.
    pub fn add_remote_crate_root(
        &mut self,
        crate_name: &str,
        file_path: &Utf8Path,
        compile_env: CompileEnv,
    ) -> Result<()> {
        self._add_crate_root(crate_name, file_path, compile_env, true)
    }

    /// Names of the crates that we haven't parsed, but that we need to resolve paths
    ///
    /// These are the crates that remote types are declared for.
    /// This resolves items to find them.
    /// Call it again after adding crates, since those can re-export items from other crates.
    pub fn unparsed_crates(&mut self) -> Result<BTreeSet<String>> {
        self.resolve_items()?;
        Ok(self
            .unparsed_crates
            .iter()
            .filter(|name| !self.crate_roots.keys().any(|ident| ident == name))
            .cloned()
            .collect())
    }

    fn _add_crate_root(
        &mut self,
        crate_name: &str,
        file_path: &Utf8Path,
        compile_env: CompileEnv,
        remote: bool,
    ) -> Result<()> {
        let crate_name = crate_name.replace("-", "_");
        let ident = format_ident!("{crate_name}");
        let module = Module::new_crate_root(ident.clone(), file_path, &compile_env)?;
        self.crate_roots.insert(
            ident.clone(),
            CrateRoot {
                module: Item::Module(module),
                compile_env,
                remote,
            },
        );
        Ok(())
    }

    pub fn lookup_root_module_mut(&mut self, crate_name: &str) -> Option<&mut Module> {
        self.crate_roots_mut()
            .find(|c| c.ident == crate_name.replace("-", "_"))
    }

    pub fn crate_root(&self, ident: &Ident) -> Option<&Module> {
        self.crate_roots.get(ident).map(CrateRoot::module)
    }

    pub fn crate_roots(&self) -> impl Iterator<Item = &Module> {
        self.crate_roots.values().map(CrateRoot::module)
    }

    pub fn crate_roots_and_paths(&self) -> impl Iterator<Item = (RPath<'_>, &Module)> {
        self.crate_roots
            .values()
            .map(|crate_root| (RPath::new(&crate_root.module), crate_root.module()))
    }

    pub fn crate_roots_mut(&mut self) -> impl Iterator<Item = &mut Module> {
        self.crate_roots.values_mut().map(CrateRoot::module_mut)
    }

    pub fn into_metadata_group_map(self) -> Result<MetadataGroupMap> {
        let mut cache = LookupCache::default();
        self.crate_roots
            .values()
            // We only parsed these crates to resolve paths
            .filter(|crate_root| !crate_root.remote)
            .map(|crate_root| (RPath::new(&crate_root.module), crate_root.module()))
            .map(|(mut module_path, module)| {
                let mut group = MetadataGroup {
                    namespace: uniffi_meta::NamespaceMetadata {
                        crate_name: module.ident.unraw().to_string(),
                        name: module.ident.unraw().to_string(),
                    },
                    namespace_docstring: module.docstring.clone(),
                    items: BTreeSet::default(),
                };
                module.create_metadata(&self, &mut cache, &mut module_path, &mut group)?;
                group.items.extend(
                    remote_from_impl_metadata(&self, &mut cache, &module_path)?
                        .into_iter()
                        .map(Metadata::from),
                );
                Ok((module.ident.unraw().to_string(), group))
            })
            .collect()
    }

    /// Resolve syn items into `Item` instances and add them to the IR
    ///
    /// This needs to run after adding all crates parsing, since it requires looking up module paths.
    ///
    /// This can run multiple times, for example [Self::unparsed_crates] calls it before
    /// more crates are added.  Each call only resolves the syn items that are still unresolved.
    pub fn resolve_items(&mut self) -> Result<()> {
        // cfg_select! macros first, since they can generate other items
        resolve_cfg_select_macros(self)?;
        // Simple items next
        resolve_simple_items(self)?;
        // UniFFI macros next.
        //
        // We need to lookup the Rust type for `custom_type!` calls, which is handled by `resolve_simple_items`
        resolve_uniffi_macros(self)?;
        // Remote types next, now that we know all of them
        resolve_remote_items(self)?;
        // Last is trait impls
        //
        // We need to look up which type the trait was implemented for,
        // which is handled by the previous items
        resolve_trait_items(self)?;
        Ok(())
    }

    /// Visit modules and their unresolved items
    ///
    /// Calls the visitor with (crate_root, module, module_path, unresolved_item) tuples.
    ///
    /// If visitors handle the unresolved_item, they should return `VisitUnresolvedItem::Remove` to
    /// remove it from the list.
    pub fn visit_unresolved_items<'ir>(
        &'ir self,
        mut visitor: impl FnMut(&CrateRoot, &'ir Module, &RPath<'ir>, &syn::Item) -> VisitUnresolvedItem,
    ) {
        self.try_visit_unresolved_items(|crate_root, module, path, unresolved| {
            Ok(visitor(crate_root, module, path, unresolved))
        })
        .unwrap()
    }

    /// Failable version of `visit_unresolved_items`
    pub fn try_visit_unresolved_items<'ir>(
        &'ir self,
        mut visitor: impl FnMut(
            &CrateRoot,
            &'ir Module,
            &RPath<'ir>,
            &syn::Item,
        ) -> Result<VisitUnresolvedItem>,
    ) -> Result<()> {
        for crate_root in self.crate_roots.values() {
            let mut stack = vec![(crate_root.module(), RPath::new(&crate_root.module))];
            while let Some((module, path)) = stack.pop() {
                // take the unresolved items so we can process them
                let mut unresolved = module.unresolved_items.take();
                let mut err = None;
                unresolved.retain(|unresolved_item| {
                    if err.is_some() {
                        return true;
                    }
                    match visitor(crate_root, module, &path, unresolved_item) {
                        Ok(VisitUnresolvedItem::Keep) => true,
                        Ok(VisitUnresolvedItem::Remove) => false,
                        Err(e) => {
                            // visit failed, keep the rest of the items
                            err = Some(e);
                            true
                        }
                    }
                });
                module.extend_unresolved_items(unresolved);

                // Return errors now
                if let Some(e) = err {
                    return Err(e);
                }

                // find child modules to visit
                for item in module.items.iter() {
                    if let Item::Module(m) = item {
                        stack.push((m, path.append_child(item)));
                    }
                }
            }
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn new_for_test(test_sources: &[&str]) -> Self {
        Self::new_for_test_with_env(test_sources, CompileEnv::new_for_test())
    }

    #[cfg(test)]
    pub fn new_for_test_with_env(test_sources: &[&str], env: CompileEnv) -> Self {
        let mut ir = Self::default();
        for test_source in test_sources.iter() {
            ir.add_crate_root(
                test_source,
                &camino::Utf8PathBuf::from(format!("src/test_src/{test_source}.rs")),
                env.clone(),
            )
            .unwrap();
        }
        ir.resolve_items().expect("resolve_items failed");
        ir
    }

    /// Like `new_for_test`, but also adds the crates from `remote_sources`
    /// that remote types are declared for.
    #[cfg(test)]
    pub fn new_for_test_with_remote_crates(test_sources: &[&str], remote_sources: &[&str]) -> Self {
        let mut ir = Self::new_for_test(test_sources);
        loop {
            let mut added_crate = false;
            for crate_name in ir.unparsed_crates().unwrap() {
                if remote_sources.contains(&crate_name.as_str()) {
                    ir.add_remote_crate_root(
                        &crate_name,
                        &camino::Utf8PathBuf::from(format!("src/test_src/{crate_name}.rs")),
                        CompileEnv::new_for_test(),
                    )
                    .unwrap();
                    added_crate = true;
                }
            }
            if !added_crate {
                break;
            }
        }
        ir
    }
}

pub enum VisitUnresolvedItem {
    /// Keep the unresolved item for a later pass
    Keep,
    /// Remove the unresolved item after resolving it
    Remove,
}

impl CrateRoot {
    pub fn module_item(&self) -> &Item {
        &self.module
    }

    pub fn module(&self) -> &Module {
        match &self.module {
            Item::Module(module) => module,
            item => panic!("crate_root.module is not Item::Module ({item:?})"),
        }
    }

    pub fn module_mut(&mut self) -> &mut Module {
        match &mut self.module {
            Item::Module(module) => module,
            item => panic!("crate_root.module is not Item::Module ({item:?})"),
        }
    }

    pub fn udl_name(&self) -> Result<Option<String>> {
        // The UDL name could be set by any module, visit them all
        let mut todo = vec![self.module()];
        let mut udl_names = vec![];
        while let Some(module) = todo.pop() {
            if let Some(udl_name) = &module.udl_name {
                udl_names.push(udl_name);
            }

            // find child modules to visit
            for item in module.items.iter() {
                if let Item::Module(m) = item {
                    todo.push(m);
                }
            }
        }
        match udl_names.as_slice() {
            [] => Ok(None),
            [udl_name] => Ok(Some(udl_name.to_string())),
            _ => Err(Error::new_without_location(MultipleUdlIncludes(
                udl_names.into_iter().cloned().collect(),
            ))),
        }
    }
}

/// Set of IR changes that we can apply later
///
/// The main use for this is to collect a bunch of changes inside a `try_visit_unresolved_items`
/// closure where we have a shared reference to the IR, then apply those changes later when we can
/// take a mutable reference.
#[derive(Default)]
pub struct IrChanges {
    // Map module ids to items to add
    items: HashMap<usize, Vec<Item>>,
    // Map module ids to syn items
    syn_items: HashMap<usize, Vec<syn::Item>>,
}

impl IrChanges {
    pub fn add(&mut self, module_id: usize, item: Item) {
        self.items.entry(module_id).or_default().push(item);
    }

    pub fn extend(&mut self, module_id: usize, items: impl IntoIterator<Item = Item>) {
        self.items.entry(module_id).or_default().extend(items);
    }

    pub fn add_syn(&mut self, module_id: usize, item: syn::Item) {
        self.syn_items.entry(module_id).or_default().push(item);
    }

    pub fn extend_syn_items(
        &mut self,
        module_id: usize,
        items: impl IntoIterator<Item = syn::Item>,
    ) {
        self.syn_items.entry(module_id).or_default().extend(items);
    }

    pub fn apply(mut self, ir: &mut Ir) -> Result<()> {
        for crate_root in ir.crate_roots.values_mut() {
            let mut stack = vec![];
            match &mut crate_root.module {
                Item::Module(module) => stack.push(module),
                item => panic!("crate_root.module is not Item::Module ({item:?})"),
            }
            while let Some(module) = stack.pop() {
                if let Some(items) = self.items.remove(&module.id) {
                    module.items.extend(items);
                }
                if let Some(unresolved_items) = self.syn_items.remove(&module.id) {
                    module.add_items(&crate_root.compile_env, unresolved_items)?;
                }
                for item in module.items.iter_mut() {
                    if let Item::Module(m) = item {
                        stack.push(m);
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod test {
    use std::{collections::BTreeSet, str::FromStr};

    use target_lexicon::Triple;
    use uniffi_meta::Metadata;

    use crate::{CompileEnv, Ir};

    #[test]
    fn test_create_metadata() {
        let ir = Ir::new_for_test(&["full_interface"]);
        let metadata_group_map = ir.into_metadata_group_map().unwrap();
        let metadata_group = metadata_group_map.get("full_interface").unwrap();
        assert_eq!(
            metadata_group.namespace_docstring,
            Some("Module docstring".into())
        );
        let expected = expect_test::expect_file!["./expect/full_interface.txt"];
        expected.assert_eq(&format!("{:#?}", metadata_group.items));
    }

    fn feature_detection_items(target: &str, features: &[&str]) -> BTreeSet<String> {
        let target = Triple::from_str(target).unwrap();
        let features = features.iter().map(|s| s.to_string()).collect();
        let env = CompileEnv::new(target, features);
        let ir = Ir::new_for_test_with_env(&["feature_detection"], env);
        let mut metadata_group_map = ir.into_metadata_group_map().unwrap();
        let metadata_group = metadata_group_map.remove("feature_detection").unwrap();
        let mut items = BTreeSet::default();
        for item in metadata_group.items.into_iter() {
            match item {
                Metadata::Func(f) => {
                    items.insert(format!("func:{}", f.name));
                }
                Metadata::Object(o) => {
                    items.insert(format!("obj:{}", o.name));
                }
                Metadata::Method(m) => {
                    items.insert(format!("method:{}:{}", m.self_name, m.name));
                }
                Metadata::CallbackInterface(c) => {
                    items.insert(format!("cbi:{}", c.name));
                }
                Metadata::Record(r) => {
                    items.insert(format!("rec:{}", r.name));
                    for f in r.fields {
                        items.insert(format!("field:{}:{}", r.name, f.name));
                    }
                }
                Metadata::Enum(e) => {
                    if e.shape.is_error() {
                        items.insert(format!("error:{}", e.name));
                    } else {
                        items.insert(format!("enum:{}", e.name));
                    }
                    for v in e.variants {
                        items.insert(format!("variant:{}:{}", e.name, v.name));
                    }
                }
                Metadata::CustomType(c) => {
                    items.insert(format!("custom_type:{}", c.name));
                }
                _ => (),
            }
        }
        items
    }

    #[test]
    fn test_feature_detection() {
        assert_eq!(
            feature_detection_items("x86_64-unknown-linux-gnu", &["feature1"]),
            BTreeSet::from([
                "rec:Feature1".into(),
                "field:Feature1:cfg_true_field".into(),
                "rec:CfgTrueModRecord".into(),
                "func:feature2_or_x86_64".into(),
                "func:feature2_xor_x86_64".into(),
                "func:renamed_feature1".into(),
                "func:cfg_true_fn".into(),
                "func:cfg_not_false_fn".into(),
                "func:cfg_true_and_feature1".into(),
                "func:cfg_attr_true".into(),
                "enum:EnumOrError".into(),
                "obj:Object".into(),
            ]),
        );
        assert_eq!(
            feature_detection_items("x86_64-unknown-linux-gnu", &["feature2"]),
            BTreeSet::from([
                "enum:NotFeature1".into(),
                "variant:NotFeature1:CfgTrueVariant".into(),
                "rec:CfgTrueModRecord".into(),
                "func:feature2_and_x86_64".into(),
                "func:feature2_or_x86_64".into(),
                "func:renamed_no_feature1".into(),
                "func:cfg_true_fn".into(),
                "func:cfg_not_false_fn".into(),
                "func:cfg_false_or_feature2".into(),
                "func:cfg_attr_true".into(),
                "error:EnumOrError".into(),
                "obj:Object".into(),
            ]),
        );
        assert_eq!(
            feature_detection_items("aarch64-apple-darwin", &["feature2", "feature3"]),
            BTreeSet::from([
                "enum:NotFeature1".into(),
                "variant:NotFeature1:Feature3".into(),
                "variant:NotFeature1:CfgTrueVariant".into(),
                "rec:CfgTrueModRecord".into(),
                "func:feature2_xor_x86_64".into(),
                "func:feature2_or_x86_64".into(),
                "func:renamed_no_feature1".into(),
                "func:cfg_true_fn".into(),
                "func:cfg_not_false_fn".into(),
                "func:cfg_false_or_feature2".into(),
                "func:cfg_attr_true".into(),
                "error:EnumOrError".into(),
                "obj:Object".into(),
            ]),
        );
        assert_eq!(
            feature_detection_items("x86_64-unknown-linux-gnu", &["feature1", "feature2"]),
            BTreeSet::from([
                "rec:Feature1".into(),
                "field:Feature1:feature_2".into(),
                "field:Feature1:cfg_true_field".into(),
                "rec:CfgTrueModRecord".into(),
                "func:feature2_or_x86_64".into(),
                "func:feature2_and_x86_64".into(),
                "func:renamed_feature1".into(),
                "func:cfg_true_fn".into(),
                "func:cfg_not_false_fn".into(),
                "func:cfg_true_and_feature1".into(),
                "func:cfg_false_or_feature2".into(),
                "func:cfg_attr_true".into(),
                "enum:EnumOrError".into(),
                "obj:Object".into(),
                "method:Object:feature_1_and_2".into(),
            ]),
        );
    }

    #[test]
    fn test_udl_path() {
        let ir = Ir::new_for_test(&["udl_include"]);
        let crate_root = ir
            .crate_roots
            .values()
            .find(|cr| cr.module().ident == "udl_include")
            .unwrap();
        assert_eq!(crate_root.udl_name().unwrap(), Some("test_udl_name".into()));
    }
}
