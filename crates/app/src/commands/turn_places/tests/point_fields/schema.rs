//! Walk the declared Rust types, including empty lists and absent options.
//! Provenance: CamCraft operation declarations and the Rust syntax tree.

use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path};
use syn::{Fields, GenericArgument, Item, PathArguments, Type, Visibility};

/// Walk *both* definitions of a shared name (e.g. the milling and sheet
/// ContourFinish). Choosing one based on directory order could hide a point.
#[derive(Default)]
pub(super) struct Schema {
    definitions: BTreeMap<String, Vec<Item>>,
}

#[derive(Default)]
struct Walk {
    active: BTreeSet<String>,
    points: Vec<String>,
}

impl Schema {
    pub(super) fn read() -> Self {
        let mut schema = Self::default();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for dir in ["src/operation/types", "../motion/src", "../tools/src", "../cl/src", "../geometry/src"] {
            schema.index(&root.join(dir));
        }
        schema
    }

    fn index(&mut self, dir: &Path) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                self.index(&path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let src = fs::read_to_string(&path).unwrap();
                if ["pub struct", "pub enum", "pub type"].iter().any(|tag| src.contains(tag)) {
                    self.add(syn::parse_file(&src).unwrap_or_else(|e| panic!("{}: {e}", path.display())));
                }
            }
        }
    }

    fn add(&mut self, file: syn::File) {
        for item in file.items {
            let (name, vis) = match &item {
                Item::Struct(v) => (&v.ident, &v.vis),
                Item::Enum(v) => (&v.ident, &v.vis),
                Item::Type(v) => (&v.ident, &v.vis),
                _ => continue,
            };
            if matches!(vis, Visibility::Public(_)) {
                self.definitions.entry(name.to_string()).or_default().push(item);
            }
        }
    }

    pub(super) fn variants(&self) -> impl Iterator<Item = &syn::Variant> {
        let [Item::Enum(params)] = self.definitions["OpParams"].as_slice() else { panic!("expected one OpParams") };
        params.variants.iter()
    }

    pub(super) fn points(&self, variant: &syn::Variant) -> Vec<String> {
        let mut out = Walk::default();
        self.fields(&variant.fields, "", &mut out);
        out.points
    }

    fn fields(&self, fields: &Fields, prefix: &str, out: &mut Walk) {
        for (i, field) in fields.iter().enumerate() {
            let name = match &field.ident {
                Some(id) => id.to_string(),
                None if fields.len() == 1 => String::new(),
                None => i.to_string(),
            };
            let path = if prefix.is_empty() || name.is_empty() { format!("{prefix}{name}") } else { format!("{prefix}.{name}") };
            // Include the older two-scalar representation of XY.
            if floating(&field.ty) && (matches!(name.as_str(), "x" | "y") || name.ends_with("_x") || name.ends_with("_y")) {
                out.points.push(path);
            } else {
                self.walk(&field.ty, &path, out);
            }
        }
    }

    fn walk(&self, ty: &Type, path: &str, out: &mut Walk) {
        match ty {
            Type::Array(a) if floating(&a.elem) => out.points.push(path.to_owned()),
            Type::Array(a) => self.walk(&a.elem, path, out),
            Type::Tuple(t) if t.elems.len() >= 2 && t.elems.iter().all(floating) => out.points.push(path.to_owned()),
            Type::Tuple(t) => {
                for (i, elem) in t.elems.iter().enumerate() {
                    self.walk(elem, &format!("{path}.{i}"), out);
                }
            }
            Type::Reference(r) => self.walk(&r.elem, path, out),
            Type::Path(p) => {
                let seg = p.path.segments.last().unwrap();
                let id = seg.ident.to_string();
                match id.as_str() {
                    "Point2" | "Point3" => out.points.push(path.to_owned()),
                    "bool" | "f32" | "f64" | "u8" | "u16" | "u32" | "u64" | "u128" | "i32" | "usize" | "String" | "str" => {}
                    "Option" | "Vec" | "Box" => {
                        let PathArguments::AngleBracketed(args) = &seg.arguments else { panic!("{path}: missing element") };
                        for arg in &args.args {
                            let GenericArgument::Type(inner) = arg else { panic!("{path}: expected a type") };
                            self.walk(inner, path, out);
                        }
                    }
                    "SinkerOrbit" => self.named("Orbit", path, out),
                    "SinkerSideDirection" => self.named("SideDirection", path, out),
                    _ => self.named(&id, path, out),
                }
            }
            _ => panic!("{path}: extend the parameter type walk"),
        }
    }

    fn named(&self, name: &str, path: &str, out: &mut Walk) {
        assert!(out.active.insert(name.to_owned()), "{path}: recursive type {name}");
        let declarations = self.definitions.get(name).unwrap_or_else(|| panic!("{path}: cannot inspect {name}"));
        for item in declarations {
            match item {
                Item::Type(alias) => self.walk(&alias.ty, path, out),
                Item::Struct(s) => self.fields(&s.fields, path, out),
                Item::Enum(e) => {
                    for v in &e.variants {
                        self.fields(&v.fields, &format!("{path}.{}", v.ident), out);
                    }
                }
                _ => unreachable!(),
            }
        }
        out.active.remove(name);
    }
}

fn floating(ty: &Type) -> bool {
    matches!(ty, Type::Path(p) if p.path.is_ident("f64") || p.path.is_ident("f32"))
}

#[test]
fn an_empty_nested_list_still_exposes_a_new_point_field() {
    let mut schema = Schema::default();
    schema.add(
        syn::parse_file(
            "
        pub enum OpParams { New { torch: Option<Vec<Block>> } }
        pub struct Block { signal: Option<(String, Vec<At>)> }
        pub type At = [f64; 2];
    ",
        )
        .unwrap(),
    );
    assert_eq!(schema.points(schema.variants().next().unwrap()), ["torch.signal.1"]);
}
