//! OpenAPI does not include every mounted v1 route. Read the production Axum
//! registrations as Rust syntax so a new method on an existing path also fails coverage.
use super::ROUTES;
use std::{collections::BTreeSet, fs, path::Path};
use syn::{Expr, ExprCall, ExprMethodCall, ItemMod, Lit, visit::Visit};

type Operations = BTreeSet<(String, String)>;

fn normalized(path: &str) -> String {
    path.split('/')
        .map(|part| if part.starts_with('{') { "{}" } else { part })
        .collect::<Vec<_>>()
        .join("/")
}

fn methods(router: &Expr, path: &str, operations: &mut Operations) {
    let name = match router {
        Expr::MethodCall(call) => {
            methods(&call.receiver, path, operations);
            call.method.to_string()
        }
        Expr::Call(ExprCall { func, .. }) => {
            let Expr::Path(f) = &**func else {
                panic!("unrecognized method router for {path}")
            };
            f.path.segments.last().unwrap().ident.to_string()
        }
        _ => panic!("classify the method router for {path}"),
    };
    if name == "layer" {
        return;
    }
    assert!(
        matches!(
            name.as_str(),
            "get" | "post" | "put" | "delete" | "patch" | "options" | "head" | "trace"
        ),
        "classify {name} for {path}"
    );
    operations.insert((name.to_uppercase(), normalized(path)));
}

struct Mounts(Operations);
impl<'ast> Visit<'ast> for Mounts {
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        let test_module = module.attrs.iter().any(|a| {
            a.path().is_ident("cfg") && a.parse_args::<syn::Ident>().is_ok_and(|i| i == "test")
        });
        if !test_module {
            syn::visit::visit_item_mod(self, module);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if call.method == "route" {
            let Some(Expr::Lit(literal)) = call.args.first() else {
                panic!("inspect nonliteral route for player permission coverage")
            };
            if let Lit::Str(path) = &literal.lit {
                let path = path.value();
                if path.starts_with("/v1/") {
                    methods(&call.args[1], &path, &mut self.0);
                }
            }
        }
        syn::visit::visit_expr_method_call(self, call);
    }
}

fn inspect(dir: &Path, visitor: &mut Mounts) {
    for file in fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        if path.is_dir() {
            inspect(&path, visitor);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let source = fs::read_to_string(path).unwrap();
            if source.contains("route") && source.contains("/v1/") {
                visitor.visit_file(&syn::parse_file(&source).unwrap());
            }
        }
    }
}

#[test]
fn every_mounted_v1_method_has_an_explicit_disposition() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut mounted = Mounts(BTreeSet::new());
    for dir in ["transport-http/src", "server/src"] {
        inspect(&crates.join(dir), &mut mounted);
    }
    let catalog = ROUTES
        .iter()
        .map(|r| (r.method.to_owned(), normalized(r.path)))
        .collect::<Operations>();
    let missing: Vec<_> = mounted.0.difference(&catalog).collect();
    let obsolete: Vec<_> = catalog.difference(&mounted.0).collect();
    assert!(
        missing.is_empty() && obsolete.is_empty(),
        "unclassified mounts: {missing:?}; unmounted entries: {obsolete:?}"
    );
}
