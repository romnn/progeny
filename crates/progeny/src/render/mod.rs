//! Rendering: pure functions from frozen contracts to source text.
//!
//! Three packagings of one rendering. **Crate mode** writes one manifest and `src` tree;
//! **Workspace mode** places the types, client, and server behind crate boundaries; **module mode**
//! writes the same modules nested into one file, for `include!` from a build script or for checking
//! in. One renderer, three wrappers, no forked logic — so a change to how a type is written cannot
//! land in one packaging and not the others.
//!
//! **Determinism is an output invariant**: the same document, configuration and progeny version
//! render byte-identical source. Everything here iterates `BTreeMap`s and `Vec`s in a fixed order,
//! and the corpus harness generates every document twice per run and compares.

// `client`, `operations`, `server` and `types` are crate-visible rather than private because the
// probe harness reuses their naming — type paths, group, response and route names — instead of
// growing a second copy that could drift from what is actually rendered.
mod baseline;
pub(crate) mod client;
mod doc_code;
mod json_schema;
mod lenient;
mod manifest;
pub(crate) mod operations;
mod serde_impl;
pub(crate) mod server;
pub(crate) mod types;

use std::collections::BTreeMap;

use camino::Utf8PathBuf;
use proc_macro2::TokenStream;
use quote::quote;

use self::baseline::BaselineUse;
use crate::api::ApiModel;
use crate::config::{Config, Decoding, Packaging};
use crate::contract::Contracts;

/// Render the contracts and the API model into the files a caller writes out.
pub(crate) fn run(
    contracts: &Contracts,
    api: &ApiModel,
    config: &Config,
) -> BTreeMap<Utf8PathBuf, String> {
    // `emit.types = false` cannot arrive here: `generate` refuses it, because an empty rendering
    // with a success code would be a silent no-op.
    let mut files = BTreeMap::new();
    // An operation nobody can call is not worth a module: a description with no paths generates a
    // type layer and stops there, rather than emitting a `Client` with no methods and the whole
    // HTTP dependency behind it.
    let has_operations = !api.operations().is_empty();
    let http = config.emit.client && has_operations;
    // Whether any operation declared pagination, which is what decides whether the generated crate
    // depends on the stream machinery at all.
    let streams = http
        && api
            .operations()
            .iter()
            .any(|operation| operation.pagination.is_some());
    // The same rule on the serving side, with one extra condition: a description whose every route
    // the router refused has no trait methods to implement, and a trait nobody can implement is not
    // a module.
    let serves = config.emit.server
        && api
            .operations()
            .iter()
            .any(|operation| operation.registrable.is_some());
    let external_api_modules = config.packaging == Packaging::Workspace;
    let decoding = decoding(contracts, api, config);
    let types::Rendered { root, read } =
        types::render(contracts, api, http || serves, external_api_modules, config);
    let mut types_body = schema_type_lints();
    types_body.extend(root);
    types_body.extend(read);
    if decoding.is_lenient() {
        // The report vocabulary beside the types it describes, so a consumer of the types crate
        // alone can name what a read form's decoder hands back.
        let vocabulary = crate::contract::REPORT.map(|name| quote::format_ident!("{name}"));
        types_body.extend(quote! { pub use super::support::{#(#vocabulary),*}; });
    }
    // Under the same gate as the client and regardless of `Emit`: the module has no dependency,
    // so a flag would be a knob nothing needs, and nothing to call is nothing to reflect.
    let operations_body = has_operations.then(|| operations::render(api));
    let client_body = http.then(|| {
        let mut body = schema_type_lints();
        body.extend(client::render(
            api,
            contracts,
            config,
            client_decoding(api, decoding),
        ));
        body
    });
    let server_body = serves.then(|| {
        let mut body = schema_type_lints();
        body.extend(server::render(api, contracts, config));
        body
    });
    let mut modules = vec![("types", types_body.clone())];
    for (name, body) in [
        ("operations", &operations_body),
        ("client", &client_body),
        ("server", &server_body),
    ] {
        if let Some(body) = body {
            modules.push((name, body.clone()));
        }
    }
    if let Some(support) = support_module(contracts, api, config, http, serves, decoding) {
        modules.push(("support", support));
    }

    let mut baseline = BaselineUse::default();
    let one_crate = |baseline| manifest::OneCrate {
        contracts,
        api,
        config,
        client: http,
        server: serves,
        streams,
        baseline,
    };
    match config.packaging {
        Packaging::Crate => {
            let root = source(&crate_root(&modules), None, &mut baseline);
            files.insert("src/lib.rs".into(), root);
            for (name, tokens) in modules {
                let module = source(&tokens, module_feature(name), &mut baseline);
                files.insert(format!("src/{name}.rs").into(), module);
            }
            files.insert("Cargo.toml".into(), one_crate(&baseline).manifest());
        }
        Packaging::Module => {
            let module = source(&inline_modules(&modules), None, &mut baseline);
            let notice = one_crate(&baseline).module_notice();
            files.insert("progeny.rs".into(), notice + &module);
        }
        Packaging::Workspace => {
            files.extend(workspace_files(
                contracts,
                api,
                config,
                decoding,
                streams,
                &types_body,
                operations_body.as_ref(),
                client_body.as_ref(),
                server_body.as_ref(),
            ));
        }
    }
    files
}

/// The inner attribute each module that spells the description's types opens with: the types, the
/// client and the server.
///
/// A field or a variant payload is as nested as its schema, and whether that trips
/// `type_complexity` depends on the consumer's `type-complexity-threshold` and on Clippy's scoring,
/// neither of which the generator can see.
/// So it is an `allow` rather than an `expect`, which would be unfulfilled, and so a warning in the
/// consumer's build, wherever the lint does not fire.
/// Inner rather than outer, because `clippy::allow_attributes` lints only the outer form.
fn schema_type_lints() -> TokenStream {
    quote! {
        #![allow(
            clippy::type_complexity,
            reason = "every type mirrors the description's schemas, nested as deeply as they are"
        )]
    }
}

/// The support module of a one-crate or module rendering, when anything calls into it.
///
/// Emitted only when something calls into it: an unused module is compile time the consumer did
/// not ask for. An upload field counts — the types module spells `support::Upload` even when
/// no hand-written serde and no edge asked for the module.
/// A `time` value anywhere, a type or the API surface, is spelled `support::Rfc3339`.
fn support_module(
    contracts: &Contracts,
    api: &ApiModel,
    config: &Config,
    http: bool,
    serves: bool,
    decoding: crate::support::Decoding,
) -> Option<TokenStream> {
    let rfc3339 = manifest::crates_named(Some(contracts), Some(api), config).time;
    let needed = http
        || serves
        || serde_impl::needed(contracts)
        || contracts.uses_upload()
        || contracts.uses_presence()
        || decoding.is_lenient()
        || rfc3339;
    if !needed {
        return None;
    }
    let mut support = crate::support::tokens(
        http,
        serves,
        config.packaging == Packaging::Crate,
        config.body_limit,
        contracts.uses_presence().into(),
        decoding,
        (http && !api.schemes().is_empty()).into(),
    );
    if rfc3339 {
        support.extend(crate::support::rfc3339_tokens());
    }
    Some(support)
}

/// The one-file module: every module written out inline.
fn inline_modules(modules: &[(&str, TokenStream)]) -> TokenStream {
    let nested = modules.iter().map(|(name, tokens)| {
        let ident = quote::format_ident!("{name}");
        let hidden = (*name == "support").then(|| quote! { #[doc(hidden)] });
        quote! { #hidden pub mod #ident { #tokens } }
    });
    quote! { #(#nested)* }
}

/// The one-crate root: a declaration per module, the two edges behind their features and the
/// reflection beside the types, ungated.
fn crate_root(modules: &[(&str, TokenStream)]) -> TokenStream {
    let declarations = modules.iter().map(|(name, _)| {
        let ident = quote::format_ident!("{name}");
        // The support module is not part of the generated crate's public API; it is reachable
        // because the type modules call into it and for no other reason.
        let hidden = (*name == "support").then(|| quote! { #[doc(hidden)] });
        let gated = module_feature(name).map(|feature| quote! { #[cfg(feature = #feature)] });
        quote! { #hidden #gated pub mod #ident; }
    });
    quote! {
        #![doc = " Generated by progeny. Edits are overwritten on the next run."]
        #(#declarations)*
    }
}

/// The feature that a module of the one-crate rendering is behind: the two edges have one each.
fn module_feature(module: &str) -> Option<&str> {
    matches!(module, "client" | "server").then_some(module)
}

#[expect(
    clippy::too_many_arguments,
    reason = "a workspace is the product of the model, the configuration and one rendered body \
              per crate; threading them through a struct would put the same values one \
              indirection further away"
)]
fn workspace_files(
    contracts: &Contracts,
    api: &ApiModel,
    config: &Config,
    decoding: crate::support::Decoding,
    streams: bool,
    types_body: &TokenStream,
    operations_body: Option<&TokenStream>,
    client_body: Option<&TokenStream>,
    server_body: Option<&TokenStream>,
) -> BTreeMap<Utf8PathBuf, String> {
    let mut files = BTreeMap::new();
    files.insert(
        Utf8PathBuf::from("Cargo.toml"),
        manifest::workspace(config, client_body.is_some(), server_body.is_some()),
    );
    insert_types_crate(
        &mut files,
        contracts,
        config,
        decoding,
        // The edge crates spell a `time` value in their API surface from the types crate too.
        manifest::crates_named(Some(contracts), Some(api), config).time,
        types_body,
        operations_body,
    );
    let types_crate = types_crate_ident(config);
    // Both edge crates re-export the reflection beside `types`, so `super::operations::…`
    // resolves in the server module exactly as it does in the other two packagings.
    let reflection = operations_body.map(|_| {
        quote! {
            pub use #types_crate::operations;
        }
    });
    if let Some(body) = client_body {
        insert_client_crate(
            &mut files,
            &EdgeCrate {
                api,
                config,
                types_crate: &types_crate,
                reflection: reflection.as_ref(),
                body,
            },
            client_decoding(api, decoding),
            streams,
        );
    }
    if let Some(body) = server_body {
        insert_server_crate(
            &mut files,
            &EdgeCrate {
                api,
                config,
                types_crate: &types_crate,
                reflection: reflection.as_ref(),
                body,
            },
        );
    }
    files
}

/// How the generated support decodes responses.
///
/// The configuration's choice, narrowed by what there is to decode: lenient decoding with no
/// JSON response anywhere, no typed response header and no read form has nothing to run, and the
/// decoder is left out of the support module rather than shipped for nobody. A JSON arm with no
/// schema counts — it decodes as arbitrary JSON, leniently like everything else — and so does a
/// typed header of any type, which a scalar's needs as much as a read form's.
/// A read form counts on its own, wherever it is reached from, because its `Lenient` impl names
/// the decoder.
fn decoding(contracts: &Contracts, api: &ApiModel, config: &Config) -> crate::support::Decoding {
    match config.decoding {
        Decoding::Lenient
            if contracts.has_read_forms() || reads_json(api) || reads_typed_headers(api) =>
        {
            crate::support::Decoding::Lenient(manifest::crates_named(
                Some(contracts),
                Some(api),
                config,
            ))
        }
        Decoding::Lenient | Decoding::Strict => crate::support::Decoding::Strict,
    }
}

/// How the client reads responses: as [`decoding`] says where it reads a JSON body or a typed
/// header, and strictly where it reads neither.
///
/// Narrower than the type layer's, whose read forms need the lenient decoder even where only a
/// header the client reads raw reaches them, such as an object left to the raw headers: with
/// nothing typed to read, a lenient client would ship an observer and a decoder nothing calls.
fn client_decoding(api: &ApiModel, decoding: crate::support::Decoding) -> crate::support::Decoding {
    if reads_json(api) || reads_typed_headers(api) {
        decoding
    } else {
        crate::support::Decoding::Strict
    }
}

/// Whether any response arm is a JSON body, which a client decodes as its configuration says.
fn reads_json(api: &ApiModel) -> bool {
    api.operations().iter().any(|operation| {
        operation
            .responses
            .arms
            .iter()
            .chain(&operation.responses.default)
            .any(|arm| arm.body.json_type().is_some())
    })
}

/// Whether any response arm declares a header with a typed field, which a client decodes as its
/// configuration says, whatever the arm's body is.
fn reads_typed_headers(api: &ApiModel) -> bool {
    api.operations().iter().any(|operation| {
        operation
            .responses
            .arms
            .iter()
            .chain(&operation.responses.default)
            .any(|arm| !arm.headers.is_empty())
    })
}

/// The types crate of a workspace, as the path segment its edge crates name it by.
fn types_crate_ident(config: &Config) -> syn::Ident {
    quote::format_ident!("{}_types", config.package.name.replace('-', "_"))
}

fn insert_types_crate(
    files: &mut BTreeMap<Utf8PathBuf, String>,
    contracts: &Contracts,
    config: &Config,
    decoding: crate::support::Decoding,
    rfc3339: bool,
    body: &TokenStream,
    operations_body: Option<&TokenStream>,
) {
    let mut baseline = BaselineUse::default();
    let directory = Utf8PathBuf::from(format!("{}-types", config.package.name));
    // What the support module below implements beyond the types, so the manifest declares the
    // crates it names from the decisions that emit it.
    let mut supported = decoding.lenient().unwrap_or_default();
    supported.time |= rfc3339;
    // `pub` for the same reason the one-crate packaging makes it public: an upload body field is
    // `support::Upload`, and a consumer who has to fill that field has to be able to name the
    // type — a private module would make the field itself a `private_interfaces` defect.
    let needed = serde_impl::needed(contracts)
        || contracts.uses_upload()
        || contracts.uses_presence()
        || decoding.is_lenient()
        || rfc3339;
    let support = needed.then(|| {
        quote! {
            #[doc(hidden)]
            pub mod support;
        }
    });
    let operations = operations_body.map(|_| {
        quote! {
            pub mod operations;
        }
    });
    files.insert(
        directory.join("src/lib.rs"),
        source(
            &quote! {
                #![doc = " Generated by progeny. Edits are overwritten on the next run."]
                #support
                pub mod types;
                #operations
            },
            None,
            &mut baseline,
        ),
    );
    files.insert(
        directory.join("src/types.rs"),
        source(body, None, &mut baseline),
    );
    if let Some(operations) = operations_body {
        files.insert(
            directory.join("src/operations.rs"),
            source(operations, None, &mut baseline),
        );
    }
    if needed {
        let mut support = crate::support::types_tokens(contracts.uses_presence(), decoding);
        if rfc3339 {
            support.extend(crate::support::rfc3339_tokens());
        }
        files.insert(
            directory.join("src/support.rs"),
            source(&support, None, &mut baseline),
        );
    }
    files.insert(
        directory.join("Cargo.toml"),
        manifest::types_crate(contracts, config, supported, &baseline),
    );
}

/// What an edge crate of a workspace is assembled from.
struct EdgeCrate<'a> {
    api: &'a ApiModel,
    config: &'a Config,
    /// The types crate's name as a path segment, for the re-export in the edge's root.
    types_crate: &'a syn::Ident,
    /// The operations re-export, when the types crate carries an operations module.
    reflection: Option<&'a TokenStream>,
    /// The edge module itself.
    body: &'a TokenStream,
}

fn insert_client_crate(
    files: &mut BTreeMap<Utf8PathBuf, String>,
    edge: &EdgeCrate<'_>,
    decoding: crate::support::Decoding,
    streams: bool,
) {
    let EdgeCrate {
        api,
        config,
        types_crate,
        reflection,
        body,
    } = *edge;
    let mut baseline = BaselineUse::default();
    let directory = Utf8PathBuf::from(format!("{}-client", config.package.name));
    files.insert(
        directory.join("src/lib.rs"),
        source(
            &quote! {
                #![doc = " Generated by progeny. Edits are overwritten on the next run."]
                pub use #types_crate::types;
                #reflection
                #[doc(hidden)]
                mod support;
                pub mod client;
            },
            None,
            &mut baseline,
        ),
    );
    files.insert(
        directory.join("src/client.rs"),
        source(body, None, &mut baseline),
    );
    files.insert(
        directory.join("src/support.rs"),
        source(
            &crate::support::client_tokens(client_use(api), decoding),
            None,
            &mut baseline,
        ),
    );
    files.insert(
        directory.join("Cargo.toml"),
        manifest::client_crate(api, config, streams, &baseline),
    );
}

fn insert_server_crate(files: &mut BTreeMap<Utf8PathBuf, String>, edge: &EdgeCrate<'_>) {
    let EdgeCrate {
        api,
        config,
        types_crate,
        reflection,
        body,
    } = *edge;
    let mut baseline = BaselineUse::default();
    let directory = Utf8PathBuf::from(format!("{}-server", config.package.name));
    files.insert(
        directory.join("src/lib.rs"),
        source(
            &quote! {
                #![doc = " Generated by progeny. Edits are overwritten on the next run."]
                pub use #types_crate::types;
                #reflection
                #[doc(hidden)]
                mod support;
                pub mod server;
            },
            None,
            &mut baseline,
        ),
    );
    files.insert(
        directory.join("src/server.rs"),
        source(body, None, &mut baseline),
    );
    files.insert(
        directory.join("src/support.rs"),
        source(
            &crate::support::server_tokens(config.body_limit),
            None,
            &mut baseline,
        ),
    );
    files.insert(
        directory.join("Cargo.toml"),
        manifest::server_crate(api, config, &baseline),
    );
}

/// What a workspace's client crate reaches of the runtime it may leave out.
fn client_use(api: &ApiModel) -> crate::support::ClientUse {
    crate::support::ClientUse {
        multipart: api.operations().iter().any(|operation| {
            matches!(
                operation.body,
                Some(crate::api::BodyContract::Multipart { .. })
            )
        }),
        credentials: !api.schemes().is_empty(),
    }
}

/// Format a token stream as source text, and add the crates it names to its crate's `baseline`.
///
/// `gate` is the feature the file's module is declared behind, where there is one.
///
/// `prettyplease` rather than rustfmt: a formatter that runs in-process needs no toolchain at
/// generation time and cannot be missing. A stream that does not parse as a file falls back to the
/// token text, which is still valid Rust and still compiles — a formatting failure must not be able
/// to fail a build.
fn source(tokens: &TokenStream, gate: Option<&str>, baseline: &mut BaselineUse) -> String {
    match syn::parse2::<syn::File>(tokens.clone()) {
        Ok(file) => {
            baseline.scan(&file, gate);
            prettyplease::unparse(&file)
        }
        Err(_) => tokens.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::{Value, json};
    use strum::VariantArray as _;

    use crate::config::{Config, Packaging, SerdeImpl};
    use crate::diag::Ctx;
    use crate::doc::parse as doc_parse;
    use crate::{contract, normalize, resolve, shape};

    /// Run the whole pipeline and return every rendered file.
    fn files(
        document: Value,
        config: &Config,
    ) -> eyre::Result<std::collections::BTreeMap<camino::Utf8PathBuf, String>> {
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, config, &mut ctx)?;
        let api = crate::api::build(&resolved, &shapes, &contracts, config, &mut ctx)?;
        Ok(super::run(&contracts, &api, config))
    }

    /// Generate the types module for a document.
    fn types(document: Value, config: &Config) -> eyre::Result<String> {
        Ok(files(document, config)?
            .get(camino::Utf8Path::new("src/types.rs"))
            .cloned()
            .unwrap_or_default())
    }

    /// Generate the client module for a document.
    fn client(document: Value) -> eyre::Result<String> {
        let rendered = files(document, &Config::default())?
            .get(camino::Utf8Path::new("src/client.rs"))
            .cloned()
            .unwrap_or_default();
        // The renderer falls back to unformatted tokens when a stream does not parse, which is the
        // right call for a build and the wrong one for a test that then greps the text.
        syn::parse_file(&rendered)?;
        Ok(rendered)
    }

    /// The escape hatch, named rather than defaulted to.
    ///
    /// The serde attributes only exist in this mode: they are helper attributes of the derive
    /// macros, so a type on the hand-written path carries none at all. A test about how an
    /// attribute renders has to say which mode it is about, and these did not until the default
    /// changed under them.
    fn derive_mode() -> Config {
        Config {
            serde_impl: crate::config::SerdeImpl::DeriveAlways,
            ..Config::default()
        }
    }

    fn with_schemas(schemas: Value) -> Value {
        // Built member by member rather than with `json!`, which would only borrow `schemas`.
        let mut components = serde_json::Map::new();
        components.insert("schemas".to_owned(), schemas);
        let mut root = serde_json::Map::new();
        root.insert("openapi".to_owned(), Value::String("3.1.0".to_owned()));
        root.insert("paths".to_owned(), Value::Object(serde_json::Map::new()));
        root.insert("components".to_owned(), Value::Object(components));
        Value::Object(root)
    }

    #[test_util::test]
    fn a_struct_renders_with_its_wire_names_and_its_docs() {
        let rendered = types(
            with_schemas(json!({
                "Pet": {
                    "type": "object",
                    "description": "One pet.",
                    "required": ["petName"],
                    "properties": {
                        "petName": {"type": "string", "description": "What it answers to."},
                        "type": {"type": "string"},
                        "tags": {"type": "array", "items": {"type": "string"}},
                    },
                },
            })),
            &derive_mode(),
        )?;
        assert!(rendered.contains("pub struct Pet {"), "{rendered}");
        assert!(rendered.contains("/// One pet."), "{rendered}");
        assert!(rendered.contains("/// What it answers to."), "{rendered}");
        // Case conversion on the Rust side, the wire name kept exactly.
        assert!(
            rendered.contains(r#"#[serde(rename = "petName")]"#),
            "{rendered}"
        );
        assert!(rendered.contains("pub pet_name: String"), "{rendered}");
        // A reserved word is renamed with a suffix, and says what it was.
        assert!(rendered.contains(r#"rename = "type""#), "{rendered}");
        assert!(rendered.contains("pub type_: Option<String>"), "{rendered}");
        assert!(
            rendered.contains(r#"skip_serializing_if = "Option::is_none""#),
            "{rendered}"
        );
        assert!(
            rendered.contains("pub tags: Option<Vec<String>>"),
            "{rendered}"
        );
    }

    /// A type on the hand-written path carries **no** `#[serde(...)]` attributes at all.
    ///
    /// Mandatory rather than tidy, and in two directions. They are helper attributes of the serde
    /// derive macros, so with no derive on the item they do not resolve and the crate does not
    /// compile. And any *other* derive that reads them would then see a different type than the wire
    /// format has — `schemars::JsonSchema` honours `rename` and `skip_serializing_if`, so a schema
    /// generated beside a hand-written impl would disagree with the bytes. That is the forbidden
    /// failure mode, and it is why `DeriveSet` is a closed set of attribute-blind derives, why an
    /// open derive needs the caller's ruling on serde attributes, and why a JSON Schema is written
    /// from the contract rather than derived.
    ///
    /// The wire name has to survive the move: it stops being an attribute and becomes a string in
    /// the generated impl, and this checks it is still there rather than merely gone from the type.
    #[test_util::test]
    fn a_hand_written_type_carries_no_serde_attributes_and_keeps_its_wire_name() {
        let document = with_schemas(json!({
            "Pet": {
                "type": "object",
                "required": ["petName"],
                "properties": {
                    "petName": {"type": "string"},
                    "type": {"type": "string"},
                },
            },
        }));
        let rendered = types(document, &Config::default())?;
        assert!(rendered.contains("pub struct Pet {"), "{rendered}");
        assert!(
            !rendered.contains("#[serde("),
            "{}",
            indoc::formatdoc! {"
                a hand-written type kept a serde attribute:
                {rendered}"
            }
        );
        assert!(
            !rendered.contains("derive(serde::Deserialize"),
            "{}",
            indoc::formatdoc! {"
                a hand-written type kept the derive:
                {rendered}"
            }
        );
        // The wire names moved into the impl rather than being lost with the attributes.
        assert!(rendered.contains(r#""petName""#), "{rendered}");
        assert!(rendered.contains("pub pet_name: String"), "{rendered}");
        assert!(rendered.contains("pub type_: Option<String>"), "{rendered}");
    }

    /// The source with every whitespace character removed, so an assertion about a token
    /// sequence does not depend on where the formatter broke a line.
    fn squeezed(source: &str) -> String {
        source.chars().filter(|it| !it.is_whitespace()).collect()
    }

    fn json_schema_for(selectors: &[&str]) -> Config {
        Config {
            json_schema: Some(crate::config::JsonSchemaImpls {
                types: crate::config::TypeSelection::Only(
                    selectors.iter().map(|&it| it.to_owned()).collect(),
                ),
                feature: Some("schemars".to_owned()),
            }),
            ..Config::default()
        }
    }

    /// The schema of a type on the hand-written path speaks the wire format, which is what a
    /// derive reading the absent serde attributes could not: wire names, the required member and
    /// only it, and the type itself still free of serde attributes.
    #[test_util::test]
    fn a_json_schema_names_the_wire_members_of_a_hand_written_type() {
        let rendered = types(
            with_schemas(json!({
                "Pet": {
                    "type": "object",
                    "required": ["petName"],
                    "properties": {
                        "petName": {"type": "string"},
                        "type": {"type": "string"},
                    },
                },
            })),
            &json_schema_for(&["Pet"]),
        )?;
        syn::parse_file(&rendered)?;
        assert!(!rendered.contains("#[serde("), "{rendered}");
        let flat = squeezed(&rendered);
        assert!(
            flat.contains(r#"#[cfg(feature="schemars")]impl::schemars::JsonSchemaforPet{"#),
            "{rendered}"
        );
        assert!(
            flat.contains(r#"::std::borrow::Cow::Borrowed("Pet")"#),
            "{rendered}"
        );
        for wire in ["petName", "type"] {
            assert!(
                flat.contains(&format!(r#"(::std::string::String::from("{wire}"),"#)),
                "{rendered}"
            );
        }
        for rust in ["pet_name", "type_"] {
            assert!(
                !flat.contains(&format!(r#"String::from("{rust}")"#)),
                "{rendered}"
            );
        }
        assert!(
            flat.contains(
                r#"(::std::string::String::from("required"),::serde_json::Value::Array(::std::vec::Vec::from([::serde_json::Value::from("petName")])"#
            ),
            "{rendered}"
        );
    }

    /// The schema of a union that reads a string beside objects named by their tag admits the
    /// string as the string branch's own schema, beside each tagged object, where the value is no
    /// object carrying the tag.
    #[test_util::test]
    fn a_json_schema_admits_the_branch_of_another_kind_beside_the_tagged_objects() {
        let object = |kind: &str| {
            json!({
                "type": "object", "required": ["provider"],
                "properties": {
                    "provider": {"type": "string", "enum": [kind]},
                    "model": {"type": "string"},
                },
            })
        };
        let rendered = types(
            with_schemas(json!({
                "Google": object("google"),
                "Vapi": object("vapi"),
                "Off": {"type": "string", "enum": ["off"]},
                "Detection": {"oneOf": [
                    {"$ref": "#/components/schemas/Off"},
                    {"$ref": "#/components/schemas/Google"},
                    {"$ref": "#/components/schemas/Vapi"},
                ]},
            })),
            &json_schema_for(&["Detection"]),
        )?;
        let flat = squeezed(&rendered);
        assert!(flat.contains("Off(Box<Off>),"), "{rendered}");
        assert!(flat.contains("subschema_for::<Off>()"), "{rendered}");
        // The string arm admits every value but an object with the tag, which a string never is.
        assert!(
            flat.contains(
                r#"(::std::string::String::from("not"),::serde_json::Value::Object(::serde_json::Map::from_iter([(::std::string::String::from("required"),::serde_json::Value::Array(::std::vec::Vec::from([::serde_json::Value::from("provider"),]),),),(::std::string::String::from("type"),::serde_json::Value::from("object"),),]),),),]),),::serde_json::Value::from(generator.subschema_for::<Off>()),"#
            ),
            "{rendered}"
        );
    }

    /// A read form's schema requires nothing and admits the undeclared members it keeps in
    /// `extra`, under a name that cannot collide with its strict twin's; the strict twin, not
    /// selected, gets no impl at all.
    #[test_util::test]
    fn a_read_form_schema_requires_nothing_and_admits_its_extra_members() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"post": {
                "operationId": "addPet",
                "requestBody": {"content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Pet"},
                }}},
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Pet"},
                }}}},
            }}},
            "components": {"schemas": {"Pet": {
                "type": "object",
                "required": ["petName"],
                "properties": {"petName": {"type": "string"}},
                "additionalProperties": false,
            }}},
        });
        let rendered = types(document, &json_schema_for(&["read::Pet"]))?;
        let flat = squeezed(&rendered);
        assert_eq!(
            flat.matches("impl::schemars::JsonSchemafor").count(),
            1,
            "{rendered}"
        );
        assert!(
            flat.contains(r#"::std::borrow::Cow::Borrowed("read.Pet")"#),
            "{rendered}"
        );
        assert!(
            flat.contains(
                r#"(::std::string::String::from("additionalProperties"),::serde_json::Value::Bool(true),)"#
            ),
            "{rendered}"
        );
        assert!(!flat.contains(r#"String::from("required")"#), "{rendered}");
        // The capture member is flattened, so `extra` is no property of the schema.
        assert!(!flat.contains(r#"String::from("extra")"#), "{rendered}");
    }

    /// An open derive renders behind its gate on the selected type and on what it reaches, and
    /// nowhere else; without a gate it is a plain derive.
    #[test_util::test]
    fn an_open_derive_renders_behind_its_gate_on_the_closure() {
        let document = with_schemas(json!({
            "Holder": {"type": "object", "properties": {
                "items": {"type": "array", "items": {"$ref": "#/components/schemas/Item"}},
            }},
            "Item": {"type": "object", "properties": {"name": {"type": "string"}}},
            "Unrelated": {"type": "object", "properties": {"name": {"type": "string"}}},
        }));
        let rule = |feature: Option<&str>| crate::config::ExtraDerives {
            derives: vec!["::fixtures::Fixture".to_owned()],
            types: crate::config::TypeSelection::Only(vec!["Holder".to_owned()]),
            nested: true,
            feature: feature.map(ToOwned::to_owned),
            serde_attributes: crate::config::SerdeAttributes::Ignored,
        };
        let gated = types(
            document.clone(),
            &Config {
                extra_derives: vec![rule(Some("fixtures"))],
                ..Config::default()
            },
        )?;
        syn::parse_file(&gated)?;
        let flat = squeezed(&gated);
        let attribute = r#"#[cfg_attr(feature="fixtures",derive(::fixtures::Fixture))]"#;
        assert_eq!(flat.matches(attribute).count(), 2, "{gated}");
        assert!(
            flat.contains(&format!("{attribute}pubstructHolder{{")),
            "{gated}"
        );
        assert!(
            flat.contains(&format!("{attribute}pubstructItem{{")),
            "{gated}"
        );

        let ungated = types(
            document,
            &Config {
                extra_derives: vec![rule(None)],
                ..Config::default()
            },
        )?;
        let flat = squeezed(&ungated);
        assert_eq!(
            flat.matches("#[derive(::fixtures::Fixture)]").count(),
            2,
            "{ungated}"
        );
        assert!(!flat.contains("cfg_attr"), "{ungated}");
    }

    /// A document whose every piece of prose says which position it was written for.
    fn prose_document() -> Value {
        json!({
        "openapi": "3.1.0",
        "info": {"title": "pets", "version": "1"},
        "paths": {
            "/pets": {
                "get": {
                    "operationId": "listPets",
                    "summary": "Vendor operation summary.",
                    "description": "Vendor operation description.",
                    "security": [{"key": []}],
                    "parameters": [{
                        "name": "limit",
                        "in": "query",
                        "description": "Vendor parameter description.",
                        "schema": {"type": "integer"},
                    }],
                    "responses": {
                        "404": {"description": "Vendor failure description."},
                        "200": {
                            "description": "Vendor response description.",
                            "content": {
                                "application/json": {
                                    "schema": {"$ref": "#/components/schemas/Pet"},
                                },
                            },
                        },
                    },
                },
            },
        },
        "components": {
            "securitySchemes": {
                "key": {
                    "type": "apiKey",
                    "in": "header",
                    "name": "X-Key",
                    "description": "Vendor scheme description.",
                },
            },
            "schemas": {
                "Pet": {
                    "type": "object",
                    "title": "Vendor type title.",
                    "description": "Vendor type description.",
                    "additionalProperties": {"type": "string"},
                    "properties": {
                        "name": {
                            "type": "string",
                            "deprecated": true,
                            "description": "Vendor field description.",
                        },
                        "age": {
                            "type": "integer",
                            "default": 3,
                            "description": "Vendor defaulted description.",
                        },
                    },
                },
                "Old": {
                    "type": "object",
                    "deprecated": true,
                    "description": "Vendor deprecated type description.",
                    "properties": {"name": {"type": "string"}},
                },
            },
        },
        })
    }

    /// With `docs = "none"`, no prose the document wrote reaches the generated source, while what
    /// progeny writes itself stays: every deprecation, the provenance of a type and of an input, a
    /// member's default and what a capture holds.
    #[test_util::test]
    fn turning_docs_off_drops_the_documents_prose_and_keeps_progenys_own() {
        let document = prose_document();
        let vendor = [
            "Vendor operation summary.",
            "Vendor operation description.",
            "Vendor parameter description.",
            "Vendor scheme description.",
            "Vendor type title.",
            "Vendor type description.",
            "Vendor field description.",
            "Vendor defaulted description.",
            "Vendor deprecated type description.",
            "Vendor response description.",
            "Vendor failure description.",
        ];
        let joined = |config: &Config| -> eyre::Result<String> {
            Ok(files(document.clone(), config)?
                .into_values()
                .collect::<Vec<_>>()
                .join("\n"))
        };

        let documented = joined(&Config::default())?;
        for prose in vendor {
            assert!(documented.contains(prose), "{prose}: {documented}");
        }

        let quiet = joined(&Config {
            docs: crate::config::Docs::None,
            ..Config::default()
        })?;
        for prose in vendor {
            assert!(!quiet.contains(prose), "{prose}: {quiet}");
        }
        assert_eq!(
            quiet.matches("#[deprecated]").count(),
            documented.matches("#[deprecated]").count(),
            "{quiet}"
        );
        assert!(
            quiet.contains("Members the description did not declare"),
            "{quiet}"
        );
        assert!(quiet.contains("The server assumes `3`"), "{quiet}");
        assert!(quiet.contains("/// Generated from `"), "{quiet}");
        assert!(
            quiet.contains("Sent as the `limit` query parameter."),
            "{quiet}"
        );
        assert!(quiet.contains("the `X-Key` header."), "{quiet}");
    }

    /// A generated manifest declares each gate, and the JSON Schema gate turns on an optional
    /// `schemars`; with nothing configured, neither appears anywhere.
    #[test_util::test]
    fn a_gate_is_declared_by_the_manifest_and_nothing_configured_costs_nothing() {
        let document = with_schemas(json!({
            "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
        }));
        let config = Config {
            extra_derives: vec![crate::config::ExtraDerives {
                derives: vec!["::fixtures::Fixture".to_owned()],
                types: crate::config::TypeSelection::All,
                nested: true,
                feature: Some("fixtures".to_owned()),
                serde_attributes: crate::config::SerdeAttributes::Ignored,
            }],
            ..json_schema_for(&["Pet"])
        };
        let generated = files(document.clone(), &config)?;
        let manifest = generated
            .get(camino::Utf8Path::new("Cargo.toml"))
            .ok_or_eyre("a crate manifest")?;
        assert!(
            manifest.contains(indoc::indoc! {r#"
                [features]
                fixtures = []
                schemars = ["dep:schemars"]
            "#}),
            "{manifest}"
        );
        assert!(
            manifest.contains(r#"schemars = { version = "1", optional = true }"#),
            "{manifest}"
        );

        let plain = files(document, &Config::default())?;
        for (path, text) in &plain {
            assert!(!text.contains("schemars"), "{path}: {text}");
            assert!(!text.contains("cfg_attr"), "{path}: {text}");
            assert!(!text.contains("[features]"), "{path}: {text}");
        }
    }

    #[test_util::test]
    fn the_rendered_source_parses_as_rust() {
        // Formatting is what proves the stream is syntactically valid: `prettyplease` only runs on
        // a `syn::File`, and the fallback would leave the tokens on one line.
        let rendered = types(
            with_schemas(json!({
                "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
            })),
            &Config::default(),
        )?;
        syn::parse_file(&rendered)?;
        assert!(rendered.lines().count() > 3, "{rendered}");
    }

    /// The type-namespace names a rendered module's own items take, its re-exports included.
    fn module_type_names(source: &str) -> eyre::Result<Vec<String>> {
        fn leaves(tree: &syn::UseTree, names: &mut Vec<String>) {
            match tree {
                syn::UseTree::Path(path) => leaves(&path.tree, names),
                syn::UseTree::Name(name) => names.push(name.ident.to_string()),
                syn::UseTree::Rename(rename) => names.push(rename.rename.to_string()),
                syn::UseTree::Group(group) => {
                    for tree in &group.items {
                        leaves(tree, names);
                    }
                }
                syn::UseTree::Glob(_) => {}
            }
        }
        let mut names = Vec::new();
        for item in syn::parse_file(source)?.items {
            match item {
                syn::Item::Struct(item) => names.push(item.ident.to_string()),
                syn::Item::Enum(item) => names.push(item.ident.to_string()),
                syn::Item::Trait(item) => names.push(item.ident.to_string()),
                syn::Item::Type(item) => names.push(item.ident.to_string()),
                syn::Item::Union(item) => names.push(item.ident.to_string()),
                syn::Item::Mod(item) => names.push(item.ident.to_string()),
                syn::Item::Use(item) => leaves(&item.tree, &mut names),
                _ => {}
            }
        }
        Ok(names)
    }

    /// The rendered client and server modules of `document`.
    fn client_and_server(document: Value) -> eyre::Result<[String; 2]> {
        let rendered = files(document, &Config::default())?;
        let module = |path: &str| {
            rendered
                .get(camino::Utf8Path::new(path))
                .cloned()
                .ok_or_eyre("the default configuration renders the client and the server")
        };
        Ok([module("src/client.rs")?, module("src/server.rs")?])
    }

    #[test_util::test]
    fn the_module_types_are_every_type_the_client_and_server_hold_beside_the_operations() {
        // Every name not built from `listPets`' stem is one of the modules' own, which an
        // operation's types must stay clear of; one the list misses would collide unrepaired.
        let mut held = std::collections::BTreeSet::new();
        for source in client_and_server(pets_document())? {
            held.extend(module_type_names(&source)?.into_iter().filter(|name| {
                name.starts_with(|first: char| first.is_ascii_uppercase())
                    && !name.starts_with("ListPets")
            }));
        }
        let listed = crate::api::MODULE_TYPES
            .map(str::to_owned)
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(held, listed);
    }

    #[test_util::test]
    fn operations_named_after_module_types_render_every_name_once() {
        let failing = json!({
            "200": {"description": "ok", "content": {"application/json": {"schema": {"type": "string"}}}},
            "400": {"description": "bad", "content": {"application/json": {"schema": {"type": "string"}}}},
            "404": {"description": "gone", "content": {"application/json": {"schema": {"type": "string"}}}},
        });
        let document = json!({
            "openapi": "3.1.0",
            "info": {"title": "colliding", "version": "1"},
            "paths": {
                "/a": {"get": {"operationId": "decode", "responses": failing}},
                "/b": {"get": {"operationId": "headerDecode", "responses": failing}},
                "/c": {"get": {"operationId": "bodyRead", "responses": failing}},
                "/d": {"get": {"operationId": "rejection", "responses": failing}},
            },
        });
        for source in client_and_server(document)? {
            let mut seen = std::collections::BTreeSet::new();
            let repeated: Vec<String> = module_type_names(&source)?
                .into_iter()
                .filter(|name| !seen.insert(name.clone()))
                .collect();
            assert!(repeated.is_empty(), "{repeated:?}");
        }
    }

    /// One operation returning one component: the smallest document with all three crates.
    fn pets_document() -> Value {
        json!({
            "openapi": "3.1.0",
            "info": {"title": "pets", "version": "1"},
            "paths": {
                "/pets": {
                    "get": {
                        "operationId": "listPets",
                        "responses": {
                            "200": {
                                "description": "pets",
                                "content": {
                                    "application/json": {
                                        "schema": {
                                            "type": "array",
                                            "items": {"$ref": "#/components/schemas/Pet"}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            },
            "components": {
                "schemas": {
                    "Pet": {
                        "type": "object",
                        "properties": {"name": {"type": "string"}}
                    }
                }
            }
        })
    }

    #[test_util::test]
    fn a_workspace_has_three_feature_isolated_crates() {
        let config = Config {
            packaging: Packaging::Workspace,
            ..Config::default()
        };
        let rendered = files(pets_document(), &config)?;

        let root = rendered
            .get(camino::Utf8Path::new("Cargo.toml"))
            .ok_or_eyre("workspace root manifest")?;
        assert!(root.contains(r#"members = ["api-types", "api-client", "api-server"]"#));

        let types_manifest = rendered
            .get(camino::Utf8Path::new("api-types/Cargo.toml"))
            .ok_or_eyre("types manifest")?;
        assert!(types_manifest.contains(r#"name = "api-types""#));
        assert!(types_manifest.contains(r#"edition = "2024""#));
        assert!(types_manifest.contains(r#"rust-version = "1.88""#));
        assert!(!types_manifest.contains("[features]"), "{types_manifest}");

        for half in ["client", "server"] {
            let path = format!("api-{half}/Cargo.toml");
            let manifest = rendered
                .get(camino::Utf8Path::new(&path))
                .ok_or_eyre(path)?;
            assert!(
                manifest.contains(r#"api-types = { path = "../api-types", version = "=0.1.0" }"#),
                "{manifest}"
            );
            let path = format!("api-{half}/src/lib.rs");
            let root = rendered
                .get(camino::Utf8Path::new(&path))
                .ok_or_eyre(path)?;
            assert!(root.contains("pub use api_types::types;"), "{root}");
        }

        let types_support = rendered
            .get(camino::Utf8Path::new("api-types/src/support.rs"))
            .ok_or_eyre("types support")?;
        assert!(types_support.contains("BufferVisitor"), "{types_support}");
        assert!(!types_support.contains("ResponseValue"), "{types_support}");
        assert!(!types_support.contains("Rejection"), "{types_support}");

        let client_support = rendered
            .get(camino::Utf8Path::new("api-client/src/support.rs"))
            .ok_or_eyre("client support")?;
        assert!(client_support.contains("ResponseValue"), "{client_support}");
        assert!(
            !client_support.contains("BufferVisitor"),
            "{client_support}"
        );
        assert!(!client_support.contains("Rejection"), "{client_support}");

        let server_support = rendered
            .get(camino::Utf8Path::new("api-server/src/support.rs"))
            .ok_or_eyre("server support")?;
        assert!(server_support.contains("Rejection"), "{server_support}");
        assert!(
            !server_support.contains("BufferVisitor"),
            "{server_support}"
        );
        assert!(
            !server_support.contains("ResponseValue"),
            "{server_support}"
        );

        // A README would replace the one of a repository that holds nothing but this workspace.
        assert!(!rendered.contains_key(camino::Utf8Path::new("README.md")));
    }

    /// A string enum is open under both serde strategies: the wire bytes of every listed
    /// value live in the hand-written impls, and an unlisted value has a variant of its own.
    #[test_util::test]
    fn a_fieldless_enum_keeps_the_bytes_it_had_and_is_open() {
        let document = with_schemas(json!({
            "State": {"type": "string", "enum": ["in-progress", "done", "2fa"]},
        }));
        for config in [Config::default(), derive_mode()] {
            let rendered = types(document.clone(), &config)?;
            assert!(rendered.contains("pub enum State"), "{rendered}");
            assert!(rendered.contains("InProgress,"), "{rendered}");
            assert!(rendered.contains("_2fa,"), "{rendered}");
            assert!(rendered.contains("Unknown(String),"), "{rendered}");
            // Never a serde attribute or derive: the open form has no derive encoding.
            assert!(!rendered.contains("#[serde("), "{rendered}");
            assert!(
                rendered.contains(r#""in-progress" => Some(Self::InProgress)"#),
                "{rendered}"
            );
            assert!(
                rendered.contains("serializer.serialize_str(self.as_str())"),
                "{rendered}"
            );
        }
    }

    /// A document that declares something named `unknown` gets `Unknown_` for it, and the
    /// fallback stays `Unknown`, in every kind of enum.
    #[test_util::test]
    fn a_documents_own_unknown_value_steps_aside_for_the_fallback() {
        let tagged = |tag: &str| {
            json!({"type": "object", "required": ["kind"], "properties": {
                "kind": {"type": "string", "const": tag},
            }})
        };
        let rendered = types(
            with_schemas(json!({
                "Kind": {"type": "string", "enum": ["known", "unknown", "UNKNOWN"]},
                "Source": {"oneOf": [
                    {"type": "string", "enum": ["cli", "unknown"]},
                    {"type": "object", "required": ["custom"], "properties": {
                        "custom": {"type": "string"},
                    }, "additionalProperties": false},
                ]},
                "Unknown": tagged("Unknown"),
                "Known": tagged("Known"),
                "Event": {
                    "oneOf": [
                        {"$ref": "#/components/schemas/Unknown"},
                        {"$ref": "#/components/schemas/Known"},
                    ],
                    "discriminator": {"propertyName": "kind"},
                },
                "Either": {"oneOf": [
                    {"$ref": "#/components/schemas/Unknown"},
                    {"type": "integer"},
                ]},
            })),
            &Config::default(),
        )?;
        // Each enum by itself, so one enum's names cannot satisfy another's assertions.
        let body = |name: &str| -> eyre::Result<&str> {
            let start = rendered
                .find(&format!("pub enum {name} {{"))
                .ok_or_eyre("the enum is rendered")?;
            let rest = rendered.get(start..).unwrap_or_default();
            Ok(rest
                .get(..rest.find("\n}").unwrap_or(rest.len()))
                .unwrap_or_default())
        };
        // A string, keyed, tagged and untagged enum each keep `Unknown` for their one fallback,
        // and give the declared value, or the variant holding the `Unknown` type, `Unknown_`.
        for name in ["Kind", "Source", "Event", "Either"] {
            let body = body(name)?;
            assert!(body.contains("Unknown_"), "{name}: {body}");
            assert_eq!(body.matches("Unknown(").count(), 1, "{name}: {body}");
            assert!(!body.contains("Unknown2"), "{name}: {body}");
        }
        // Two declared spellings of one name still take a suffix between themselves.
        assert!(body("Kind")?.contains("Unknown_2,"), "{rendered}");
        assert!(
            rendered.contains(r#""unknown" => Some(Self::Unknown_)"#),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_union_renders_untagged() {
        let rendered = types(
            with_schemas(json!({
                "Either": {"oneOf": [{"type": "string"}, {"type": "integer"}]},
            })),
            &Config::default(),
        )?;
        assert!(rendered.contains("#[serde(untagged)]"), "{rendered}");
        assert!(rendered.contains("Text(Box<String>)"), "{rendered}");
        assert!(rendered.contains("Integer(Box<i64>)"), "{rendered}");
    }

    /// A keyed union holds the payload under its one key behind a box, as every union does.
    #[test_util::test]
    fn a_keyed_union_boxes_its_payload() {
        let rendered = types(
            with_schemas(json!({
                "Source": {"oneOf": [
                    {"type": "string", "enum": ["cli"]},
                    {"type": "object", "required": ["custom"], "properties": {
                        "custom": {"type": "string"},
                    }, "additionalProperties": false},
                ]},
            })),
            &Config::default(),
        )?;
        assert!(rendered.contains("Custom(Box<String>)"), "{rendered}");
    }

    /// Self-naming tagged unions whose branches each carry a title: two carry only their tag, and
    /// one carries a member beside it.
    fn tag_only_branches() -> Value {
        let tag_only = |title: &str, tag: &str| {
            json!({"title": title, "type": "object", "required": ["type"], "properties": {
                "type": {"enum": [tag], "type": "string"},
            }})
        };
        with_schemas(json!({
            "ThreadStatus": {"oneOf": [
                tag_only("IdleThreadStatus", "idle"),
                {"title": "ActiveThreadStatus", "type": "object", "required": ["type", "since"],
                 "properties": {"type": {"enum": ["active"], "type": "string"},
                                "since": {"type": "integer"}}},
            ]},
            "PatchChangeKind": {"oneOf": [
                tag_only("AddPatchChangeKind", "add"),
                tag_only("DeletePatchChangeKind", "delete"),
            ]},
        }))
    }

    /// A branch that carries only the tag its union consumes is a unit variant, so no empty type
    /// exists to be shared across unions under one branch's title.
    #[test_util::test]
    fn a_branch_that_carries_only_its_tag_is_a_unit_variant() {
        let rendered = types(tag_only_branches(), &Config::default())?;
        for unit in ["Idle,", "Add,", "Delete,"] {
            assert!(rendered.contains(unit), "{unit}: {rendered}");
        }
        assert!(
            rendered.contains("Active(Box<ActiveThreadStatus>)"),
            "{rendered}"
        );
        for empty in [
            "IdleThreadStatus",
            "AddPatchChangeKind",
            "DeletePatchChangeKind",
        ] {
            assert!(!rendered.contains(empty), "{empty}: {rendered}");
        }
    }

    /// Under a policy that denies undeclared members, an empty payload reads differently from a
    /// unit variant, so it stays a struct, and each branch's keeps the name its own title gives it.
    #[test_util::test]
    fn a_tag_only_branch_that_denies_unknown_members_keeps_its_own_titled_struct() {
        let config = Config {
            unknown_fields: crate::config::UnknownFields::Deny,
            ..Config::default()
        };
        let rendered = types(tag_only_branches(), &config)?;
        for variant in [
            "Idle(Box<IdleThreadStatus>)",
            "Add(Box<AddPatchChangeKind>)",
            "Delete(Box<DeletePatchChangeKind>)",
        ] {
            assert!(rendered.contains(variant), "{variant}: {rendered}");
        }
    }

    /// A tag-only branch read only from responses keeps its read form's capture map under lenient
    /// decoding, so a member the description never declared is still kept and written back.
    /// Strict decoding has no read form, so the same branch is a unit variant there.
    #[test_util::test]
    fn a_tag_only_branch_read_only_from_responses_keeps_what_it_captures() {
        let mut document = tag_only_branches();
        document["paths"] = json!({"/status": {"get": {
            "operationId": "getStatus",
            "responses": {"200": {"description": "ok", "content": {"application/json": {
                "schema": {"$ref": "#/components/schemas/ThreadStatus"},
            }}}},
        }}});
        let lenient = types(document.clone(), &Config::default())?;
        assert!(lenient.contains("Idle(Box<IdleThreadStatus>)"), "{lenient}");
        assert!(lenient.contains("pub struct IdleThreadStatus"), "{lenient}");
        // The other union is reached by no operation, so its branches are still unit variants.
        assert!(lenient.contains("Add,"), "{lenient}");

        let config = Config {
            decoding: crate::config::Decoding::Strict,
            ..Config::default()
        };
        let strict = types(document, &config)?;
        assert!(strict.contains("Idle,"), "{strict}");
        assert!(!strict.contains("IdleThreadStatus"), "{strict}");
    }

    /// One empty payload deduplicated under a request-only union and a response-only one keeps
    /// its struct, so the response's union can name a read form that captures.
    #[test_util::test]
    fn a_deduplicated_tag_only_payload_a_response_reaches_keeps_its_struct() {
        let idle = json!({"type": "object", "required": ["type"], "properties": {
            "type": {"enum": ["idle"], "type": "string"},
        }});
        let busy = |since: &str| {
            json!({"type": "object", "required": ["type", since], "properties": {
                "type": {"enum": ["busy"], "type": "string"},
                since: {"type": "integer"},
            }})
        };
        let mut document = with_schemas(json!({
            "Sent": {"oneOf": [idle.clone(), busy("from")]},
            "Got": {"oneOf": [idle, busy("since")]},
        }));
        document["paths"] = json!({"/status": {"post": {
            "operationId": "postStatus",
            "requestBody": {"content": {"application/json": {
                "schema": {"$ref": "#/components/schemas/Sent"},
            }}},
            "responses": {"200": {"description": "ok", "content": {"application/json": {
                "schema": {"$ref": "#/components/schemas/Got"},
            }}}},
        }}});
        let rendered = types(document, &Config::default())?;
        // The request's union names the strict half and the response's the read half, so neither
        // is a unit variant.
        assert!(!rendered.contains("Idle,"), "{rendered}");
        assert_eq!(rendered.matches("Idle(Box<").count(), 2, "{rendered}");
        assert!(rendered.contains("pub extra:"), "{rendered}");
    }

    /// A tag-only branch that is a component of its own stays that component: the document named
    /// it, so it is a type a caller can name whichever union holds it.
    #[test_util::test]
    fn a_tag_only_branch_that_is_a_component_keeps_its_type() {
        let rendered = types(
            with_schemas(json!({
                "Idle": {"type": "object", "required": ["type"], "properties": {
                    "type": {"enum": ["idle"], "type": "string"},
                }},
                "Busy": {"type": "object", "required": ["type", "since"], "properties": {
                    "type": {"enum": ["busy"], "type": "string"},
                    "since": {"type": "integer"},
                }},
                "Status": {"oneOf": [
                    {"$ref": "#/components/schemas/Idle"},
                    {"$ref": "#/components/schemas/Busy"},
                ], "discriminator": {"propertyName": "type"}},
            })),
            &Config::default(),
        )?;
        assert!(rendered.contains("pub struct Idle"), "{rendered}");
        assert!(rendered.contains("Box<Idle>"), "{rendered}");
    }

    /// A tag-only branch the configuration addresses is a type the caller talks about, so it stays
    /// one, and the entry still matches something.
    #[test_util::test]
    fn a_tag_only_branch_the_configuration_addresses_keeps_its_type() {
        let config = Config {
            type_derives: std::collections::BTreeMap::from([(
                "/components/schemas/PatchChangeKind/oneOf/0".to_owned(),
                std::collections::BTreeSet::from([crate::config::Derive::Hash]),
            )]),
            ..Config::default()
        };
        let rendered = types(tag_only_branches(), &config)?;
        assert!(
            rendered.contains("Add(Box<AddPatchChangeKind>)"),
            "{rendered}"
        );
        // The branch the configuration says nothing about is still a unit variant.
        assert!(rendered.contains("Delete,"), "{rendered}");

        // A rule's selector addresses a type as surely as a per-type table does.
        let config = Config {
            json_schema: Some(crate::config::JsonSchemaImpls {
                types: crate::config::TypeSelection::Only(vec![
                    "/components/schemas/PatchChangeKind/oneOf/1".to_owned(),
                ]),
                feature: None,
            }),
            ..Config::default()
        };
        let rendered = types(tag_only_branches(), &config)?;
        assert!(
            rendered.contains("Delete(Box<DeletePatchChangeKind>)"),
            "{rendered}"
        );
    }

    /// Known values beside any string read an unlisted value as one the description allows: its
    /// fallback says so, and a lenient decode does not report it.
    #[test_util::test]
    fn an_enum_that_admits_any_other_string_reports_no_unlisted_value() {
        let mut document = with_schemas(json!({
            "Model": {"anyOf": [
                {"type": "string", "enum": ["small", "large"]},
                {"type": "string"},
            ]},
        }));
        document["paths"] = json!({"/model": {"get": {
            "operationId": "getModel",
            "responses": {"200": {"description": "ok", "content": {"application/json": {
                "schema": {"$ref": "#/components/schemas/Model"},
            }}}},
        }}});
        let rendered = types(document, &Config::default())?;
        assert!(rendered.contains("pub enum Model"), "{rendered}");
        assert!(
            rendered.contains("Any other value, which the description allows"),
            "{rendered}"
        );
        assert!(
            rendered.contains("open_string(content, site, report, |_| None)"),
            "{rendered}"
        );
    }

    /// Two inline shapes alike in every member but named by different titles stay two types, the
    /// way two alike components do: a merge would put one's name on the other.
    #[test_util::test]
    fn alike_shapes_named_by_their_titles_do_not_merge() {
        let reference = |title: &str| {
            json!({"title": title, "type": "object", "required": ["id"],
                   "properties": {"id": {"type": "string"}}})
        };
        let rendered = types(
            with_schemas(json!({
                "Membership": {"type": "object", "required": ["user", "team"], "properties": {
                    "user": reference("UserRef"),
                    "team": reference("TeamRef"),
                }},
            })),
            &Config::default(),
        )?;
        assert!(rendered.contains("pub user: UserRef"), "{rendered}");
        assert!(rendered.contains("pub team: TeamRef"), "{rendered}");
    }

    #[test_util::test]
    fn a_union_that_shape_cannot_decide_renders_its_tag() {
        let rendered = types(
            with_schemas(json!({
                "Cat": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
                "Dog": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
                "Animal": {
                    "oneOf": [
                        {"$ref": "#/components/schemas/Cat"},
                        {"$ref": "#/components/schemas/Dog"},
                    ],
                    "discriminator": {"propertyName": "kind", "mapping": {"a cat": "#/components/schemas/Cat"}},
                },
            })),
            &Config::default(),
        )?;
        assert!(rendered.contains(r#"#[serde(tag = "kind")]"#), "{rendered}");
        assert!(rendered.contains("pub enum Animal"), "{rendered}");
        // The mapped name where the document gave one, the component name where it did not.
        assert!(
            rendered.contains(r#"#[serde(rename = "a cat")]"#),
            "{rendered}"
        );
        assert!(rendered.contains("ACat(Box<Cat>)"), "{rendered}");
        assert!(rendered.contains("Dog(Box<Dog>)"), "{rendered}");
        // And the property serde consumes is gone from the variants, because a variant that still
        // declared it would be handed a payload the tag had already been taken out of.
        assert!(!rendered.contains("pub kind:"), "{rendered}");
        assert!(
            rendered.contains("pub shared: Option<String>"),
            "{rendered}"
        );
    }

    /// The accessor exists under both serde configurations, and always answers the document's
    /// wire value — the mapping a caller otherwise recovers by serializing into `serde_json`.
    #[test_util::test]
    fn a_string_enum_carries_an_accessor_for_its_wire_values() {
        let document = with_schemas(json!({
            "Status": {"type": "string", "enum": ["OPENED", "IN_CONSULTATION"]},
        }));
        for config in [Config::default(), derive_mode()] {
            let rendered = types(document.clone(), &config)?;
            // Borrowed rather than `'static`: the fallback's string lives in the value.
            assert!(
                rendered.contains("pub fn as_str(&self) -> &str"),
                "{rendered}"
            );
            assert!(
                rendered.contains(r#"Self::Opened => "OPENED""#),
                "{rendered}"
            );
            assert!(
                rendered.contains(r#"Self::InConsultation => "IN_CONSULTATION""#),
                "{rendered}"
            );
            assert!(
                rendered.contains("Self::Unknown(value) => value"),
                "{rendered}"
            );
        }
    }

    /// A multipart body's own binary member is a file part, and a file part is bytes plus the
    /// metadata — filename, its own content type — that no `String` carries.
    #[test_util::test]
    fn a_multipart_body_member_declared_binary_is_an_upload() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/dokumente": {
                    "post": {
                        "operationId": "uploadDocument",
                        "requestBody": {
                            "required": true,
                            "content": {
                                "multipart/form-data": {"schema": {"type": "object", "properties": {
                                    "file": {"type": "string", "format": "binary"},
                                    "anzeigename": {"type": "string"},
                                }}},
                            },
                        },
                        "responses": {"201": {"description": "made"}},
                    },
                },
            },
        });
        for config in [Config::default(), derive_mode()] {
            let rendered = types(document.clone(), &config)?;
            assert!(
                rendered.contains("pub file: Option<super::support::Upload>"),
                "{rendered}"
            );
            assert!(
                rendered.contains("pub anzeigename: Option<String>"),
                "{rendered}"
            );
        }
        // The support type itself ships beside the types module, whichever way the crate is
        // emitted.
        let support = files(document, &Config::default())?
            .get(camino::Utf8Path::new("src/support.rs"))
            .cloned()
            .unwrap_or_default();
        assert!(support.contains("pub struct Upload"), "{support}");
    }

    /// One file or a list of files is a list of files in a multipart body, one part for each, and
    /// a union of a file and something else is reported.
    #[test_util::test]
    fn a_multipart_member_of_one_file_or_several_is_a_list_of_files() {
        let file = json!({"type": "string", "format": "binary"});
        let body = |member: Value| {
            json!({
                "openapi": "3.1.0",
                "paths": {"/images": {"post": {
                    "operationId": "editImage",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {
                        "type": "object",
                        "required": ["image"],
                        "properties": {"image": member},
                    }}}},
                    "responses": {"200": {"description": "edited"}},
                }}},
            })
        };
        let files = json!({"type": "array", "items": file});
        let document = body(json!({"anyOf": [file, files, {"type": "null"}]}));
        let rendered = types(document.clone(), &Config::default())?;
        assert!(
            rendered.contains("pub image: Option<Vec<super::support::Upload>>"),
            "{rendered}"
        );
        assert!(!rendered.contains("pub enum"), "{rendered}");
        let unsupported = |found: &&crate::diag::Diagnostic| {
            found.class() == crate::BreakageClass::UnsupportedConstruct
        };
        let (contracts, api, diagnostics) = pipeline(document, &Config::default())?;
        let (_, parts) = sent(&contracts, &api, "edit_image")?;
        assert_eq!(parts, [("image", crate::api::PartKind::File)]);
        assert!(diagnostics.iter().find(unsupported).is_none());

        // A file or something else has no part of one kind, nor has a list of such members, and a
        // list of files does not say how many there have to be.
        let link = json!({"type": "object", "required": ["url"], "properties": {
            "url": {"type": "string"},
        }});
        let pair = json!({"type": "array", "items": file, "minItems": 2, "maxItems": 2});
        for mixed in [
            json!({"anyOf": [file, link]}),
            json!({"anyOf": [link, files]}),
            json!({"anyOf": [file, pair]}),
            json!({"type": "array", "items": {"anyOf": [file, files]}}),
        ] {
            let (_, _, diagnostics) = pipeline(body(mixed.clone()), &Config::default())?;
            let reported = diagnostics.iter().find(unsupported);
            let reported = reported.ok_or_else(|| eyre::eyre!("{mixed} is reported"))?;
            let at = reported.location().to_string();
            assert!(at.ends_with("/properties/image"), "{at}");
        }
    }

    /// Every stage up to rendering, for the tests that read the API model beside the source.
    fn pipeline(
        document: Value,
        config: &Config,
    ) -> eyre::Result<(
        contract::Contracts,
        crate::api::ApiModel,
        Vec<crate::diag::Diagnostic>,
    )> {
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, config, &mut ctx)?;
        let api = crate::api::build(&resolved, &shapes, &contracts, config, &mut ctx)?;
        Ok((contracts, api, ctx.into_diagnostics()))
    }

    /// The name of the type an operation's body sends, and the kind of each of its parts.
    fn sent<'a>(
        contracts: &'a contract::Contracts,
        api: &'a crate::api::ApiModel,
        operation: &str,
    ) -> eyre::Result<(&'a str, Vec<(&'a str, crate::api::PartKind)>)> {
        let body = api
            .operations()
            .iter()
            .find(|candidate| candidate.rust_name.as_str() == operation)
            .and_then(|found| found.body.as_ref())
            .ok_or_eyre("the operation sends a body")?;
        let mut ty = body.ty().ok_or_eyre("the body is typed")?;
        // A nullable body sends an `Option` of the type.
        while let contract::TypeRef::Option(inner) = ty {
            ty = inner;
        }
        let contract::TypeRef::Named(index) = ty else {
            eyre::bail!("{operation} sends {body:?}");
        };
        let name = contracts
            .get(*index)
            .ok_or_eyre("the body names a type")?
            .rust_name()
            .as_str();
        let parts = match body {
            crate::api::BodyContract::Multipart { parts, .. } => parts
                .iter()
                .map(|part| (part.wire_name.as_str(), part.kind))
                .collect(),
            _ => Vec::new(),
        };
        Ok((name, parts))
    }

    /// The source of one rendered struct, from its name to its closing brace.
    fn struct_source<'a>(rendered: &'a str, name: &str) -> eyre::Result<&'a str> {
        let opening = format!("pub struct {name} {{");
        let start = rendered
            .find(&opening)
            .ok_or_eyre("the struct is rendered")?;
        let rest = rendered.get(start..).unwrap_or_default();
        let end = rest.find("\n}").ok_or_eyre("the struct closes")?;
        Ok(rest.get(..end).unwrap_or_default())
    }

    #[test_util::test]
    fn a_schema_on_two_wires_is_an_upload_form_and_a_json_type() {
        // Two operations reference one schema directly, no union between them: one sends it as a
        // multipart body, the other as JSON.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/form": {"post": {
                    "operationId": "sendForm",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {"$ref": "#/components/schemas/Payload"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
                "/json": {"post": {
                    "operationId": "sendJson",
                    "requestBody": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Payload"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
            },
            "components": {"schemas": {
                "Payload": {"type": "object", "properties": {
                    "file": {"type": "string", "contentMediaType": "application/octet-stream"},
                    "note": {"type": "string"},
                }},
            }},
        });
        let config = Config::default();
        let (contracts, api, diagnostics) = pipeline(document, &config)?;

        // The multipart body sends a form of its own whose file member is a file part, and the
        // JSON body keeps the type the schema is named after.
        let (form, parts) = sent(&contracts, &api, "send_form")?;
        assert_eq!(form, "PayloadMultipart");
        assert_eq!(
            parts,
            [
                ("file", crate::api::PartKind::File),
                ("note", crate::api::PartKind::Text)
            ]
        );
        assert_eq!(sent(&contracts, &api, "send_json")?.0, "Payload");

        // The form holds an upload, with its bytes, filename and content type, and the JSON type
        // holds the caller's string, which it sends as it is.
        let rendered = super::run(&contracts, &api, &config)
            .get(camino::Utf8Path::new("src/types.rs"))
            .cloned()
            .unwrap_or_default();
        let multipart = struct_source(&rendered, "PayloadMultipart")?;
        assert!(
            multipart.contains("pub file: Option<super::support::Upload>"),
            "{rendered}"
        );
        let json = struct_source(&rendered, "Payload")?;
        assert!(json.contains("pub file: Option<String>"), "{rendered}");

        // Nothing is degraded, so nothing is reported.
        assert!(
            !diagnostics
                .iter()
                .any(|found| found.class() == crate::BreakageClass::EncodingCollapse),
            "{diagnostics:?}"
        );
    }

    #[test_util::test]
    fn a_body_declared_in_several_media_types_sends_the_upload_form_only_as_multipart() {
        // openai's container file upload declares JSON and multipart for one schema, and
        // posthog's feedback a URL-encoded form and multipart; this declares all three.
        // A second multipart body nests the schema, which makes it a JSON part there.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/files": {"post": {
                    "operationId": "createFile",
                    "requestBody": {"required": true, "content": {
                        "application/json": {"schema": {"$ref": "#/components/schemas/Attachment"}},
                        "application/x-www-form-urlencoded": {"schema": {"$ref": "#/components/schemas/Attachment"}},
                        "multipart/form-data": {"schema": {"$ref": "#/components/schemas/Attachment"}},
                    }},
                    "responses": {"204": {"description": "done"}},
                }},
                "/bundles": {"post": {
                    "operationId": "createBundle",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {
                        "$ref": "#/components/schemas/Bundle",
                    }}}},
                    "responses": {"204": {"description": "done"}},
                }},
            },
            "components": {"schemas": {
                "Attachment": {"type": "object", "properties": {
                    "file": {"type": "string", "contentMediaType": "application/octet-stream"},
                    "name": {"type": "string"},
                }},
                "Bundle": {"type": "object", "properties": {
                    "attachment": {"$ref": "#/components/schemas/Attachment"},
                    "scan": {"type": "string", "contentMediaType": "application/octet-stream"},
                }},
            }},
        });

        // JSON primary: the JSON and form methods send the ordinary type, and only the multipart
        // method sends the upload form.
        let (contracts, api, _) = pipeline(document.clone(), &Config::default())?;
        assert_eq!(sent(&contracts, &api, "create_file")?.0, "Attachment");
        assert_eq!(sent(&contracts, &api, "create_file_form")?.0, "Attachment");
        let (form, parts) = sent(&contracts, &api, "create_file_multipart")?;
        assert_eq!(form, "AttachmentMultipart");
        assert_eq!(
            parts,
            [
                ("file", crate::api::PartKind::File),
                ("name", crate::api::PartKind::Text)
            ]
        );

        // The nested reference is a JSON part of the ordinary type, whose file stays a string,
        // beside the bundle's own file part.
        let (bundle, parts) = sent(&contracts, &api, "create_bundle")?;
        assert_eq!(bundle, "Bundle");
        assert_eq!(
            parts,
            [
                ("attachment", crate::api::PartKind::Json),
                ("scan", crate::api::PartKind::File)
            ]
        );
        let rendered = super::run(&contracts, &api, &Config::default())
            .get(camino::Utf8Path::new("src/types.rs"))
            .cloned()
            .unwrap_or_default();
        let nested = struct_source(&rendered, "Bundle")?;
        assert!(
            nested.contains("pub attachment: Option<Attachment>"),
            "{rendered}"
        );

        // Multipart primary: the operation and the server's handler take the upload form.
        let config = Config {
            media_types: [(
                "/paths/~1files/post/requestBody/content".to_owned(),
                "multipart/form-data".to_owned(),
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let (contracts, api, _) = pipeline(document, &config)?;
        assert_eq!(
            sent(&contracts, &api, "create_file")?.0,
            "AttachmentMultipart"
        );
        assert_eq!(sent(&contracts, &api, "create_file_json")?.0, "Attachment");
        let server = super::run(&contracts, &api, &config)
            .get(camino::Utf8Path::new("src/server.rs"))
            .cloned()
            .unwrap_or_default();
        assert!(
            server.contains("body: super::types::AttachmentMultipart"),
            "{server}"
        );
    }

    #[test_util::test]
    fn a_named_alias_of_a_shared_body_still_sends_the_upload_form() {
        // `Wrapped` and `MaybeWrapped` name `Payload` through a single-branch `oneOf`, the second
        // beside `null`, and each is a multipart body while `Payload` itself is a JSON body.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/form": {"post": {
                    "operationId": "sendForm",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {"$ref": "#/components/schemas/Wrapped"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
                "/maybe": {"post": {
                    "operationId": "sendMaybe",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {"$ref": "#/components/schemas/MaybeWrapped"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
                "/json": {"post": {
                    "operationId": "sendJson",
                    "requestBody": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Payload"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
            },
            "components": {"schemas": {
                "Payload": {"type": "object", "properties": {
                    "file": {"type": "string", "contentMediaType": "application/octet-stream"},
                }},
                "Wrapped": {"oneOf": [{"$ref": "#/components/schemas/Payload"}]},
                "MaybeWrapped": {"oneOf": [{"$ref": "#/components/schemas/Payload"}, {"type": "null"}]},
            }},
        });
        let (contracts, api, _) = pipeline(document, &Config::default())?;

        // Both aliases send the upload form, and its file member is a file part.
        let file = [("file", crate::api::PartKind::File)];
        assert_eq!(
            sent(&contracts, &api, "send_form")?,
            ("PayloadMultipart", file.to_vec())
        );
        assert_eq!(
            sent(&contracts, &api, "send_maybe")?,
            ("PayloadMultipart", file.to_vec())
        );
        assert_eq!(sent(&contracts, &api, "send_json")?.0, "Payload");

        // The nullable alias keeps its `null` around the form.
        let maybe = api
            .operations()
            .iter()
            .find(|operation| operation.rust_name.as_str() == "send_maybe")
            .and_then(|operation| operation.body.as_ref())
            .and_then(crate::api::BodyContract::ty);
        assert!(
            matches!(maybe, Some(contract::TypeRef::Option(_))),
            "{maybe:?}"
        );
    }

    #[test_util::test]
    fn a_schema_shared_with_a_response_header_keeps_the_json_spelling_there() {
        // A response header's schema is a named-type position even though no renderer writes
        // headers yet; retyping its binary member for the multipart side would change the
        // header type's shape with nothing saying so.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/form": {"post": {
                    "operationId": "sendForm",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {"$ref": "#/components/schemas/Attachment"}}}},
                    "responses": {"204": {
                        "description": "done",
                        "headers": {"X-Echo": {"schema": {"$ref": "#/components/schemas/Attachment"}}},
                    }},
                }},
            },
            "components": {"schemas": {
                "Attachment": {"type": "object", "properties": {
                    "file": {"type": "string", "format": "binary"},
                }},
            }},
        });
        let config = Config::default();
        let (contracts, api, _) = pipeline(document, &config)?;
        // The header's type keeps the string, and the multipart body sends the upload form.
        assert_eq!(
            sent(&contracts, &api, "send_form")?.0,
            "AttachmentMultipart"
        );
        // Only the header reaches the type the schema is named after, so it takes the read form
        // alone, and the multipart body reaches the form instead.
        let header_form = contracts
            .types()
            .iter()
            .find(|contract| contract.rust_name().as_str() == "Attachment")
            .ok_or_eyre("the header's type is generated")?
            .form();
        assert_eq!(header_form, contract::Form::Lenient { strict: None });
        let rendered = super::run(&contracts, &api, &config)
            .get(camino::Utf8Path::new("src/types.rs"))
            .cloned()
            .unwrap_or_default();
        let header = struct_source(&rendered, "Attachment")?;
        assert!(header.contains("pub file: Option<String>"), "{rendered}");
    }

    #[test_util::test]
    fn a_declared_content_type_parameter_outranks_the_bodys_own() {
        // cloudflare's R2 object upload, in miniature: an octet-stream body *and* a declared
        // optional `Content-Type` header — the stored object's type is the caller's choice.
        // The body's automatic header has to yield when the parameter is set, and the server's
        // 415 gate has to stand down entirely: the description made the type caller data.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/objects/{key}": {"put": {
                    "operationId": "putObject",
                    "parameters": [
                        {"name": "key", "in": "path", "required": true, "schema": {"type": "string"}},
                        {"name": "Content-Type", "in": "header", "schema": {"type": "string"}},
                    ],
                    "requestBody": {"required": true, "content": {"application/octet-stream": {
                        "schema": {"type": "string", "contentMediaType": "application/octet-stream"},
                    }}},
                    "responses": {"204": {"description": "stored"}},
                }},
            },
        });
        // Workspace packaging: the per-edge crates are what `task corpus:compile` checks under
        // `-D warnings`.
        let config = Config {
            packaging: crate::config::Packaging::Workspace,
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let client = &rendered[camino::Utf8Path::new("api-client/src/client.rs")];
        syn::parse_file(client)?;
        assert!(
            client.contains("let mut declared_content_type = false;"),
            "{client}"
        );
        assert!(client.contains("declared_content_type = true;"), "{client}");
        assert!(client.contains("if !declared_content_type {"), "{client}");
        let server = &rendered[camino::Utf8Path::new("api-server/src/server.rs")];
        assert!(!server.contains("mismatched_media_type"), "{server}");
        // With every body op gated off, the shipped reader method still ships, under the support
        // module's own `allow(dead_code)` rather than an expectation of its own.
        let support: String = rendered[camino::Utf8Path::new("api-server/src/support.rs")]
            .split_whitespace()
            .collect();
        assert!(support.contains("fnmismatched_media_type"), "{support}");
        assert!(support.starts_with("#![allow(dead_code,"), "{support}");
        assert!(!support.contains("expect(dead_code"), "{support}");
    }

    #[test_util::test]
    fn a_path_value_that_spells_a_dot_segment_is_refused_before_the_request_exists() {
        // `id = ".."` would render `/files/../metadata`, which reqwest's URL parser folds to
        // `/metadata` — another endpoint. The segment is assembled apart and checked.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/files/{id}/metadata": {"get": {
                    "operationId": "fileMetadata",
                    "parameters": [
                        {"name": "id", "in": "path", "required": true, "schema": {"type": "string"}},
                    ],
                    "responses": {"204": {"description": "done"}},
                }},
            },
        });
        let rendered = client(document)?;
        assert!(rendered.contains("Error::UnsendablePath"), "{rendered}");
        // An empty value is refused by the same check: `/files//metadata` is not this file's
        // metadata either.
        assert!(
            rendered.contains(r#"matches!(segment.as_str(), "" | "." | "..")"#),
            "{rendered}"
        );
    }

    /// Every request carries its reading settings to the shared decoders, and an operation with
    /// no declared response, which reads no body, binds none.
    #[test_util::test]
    fn a_request_hands_its_body_reading_to_the_shared_decoder() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {
                "/pets": {"get": {
                    "operationId": "listPets",
                    "responses": {"200": {"description": "ok", "content": {
                        "application/json": {"schema": {"type": "array", "items": {"type": "string"}}},
                    }}},
                }},
                "/ping": {"get": {"operationId": "ping", "responses": {}}},
            },
        }))?;
        // One setter per request, taking a byte count or `None`, on one line like the others.
        assert!(
            rendered
                .contains("pub fn response_body_limit(mut self, bytes: impl Into<Option<usize>>)"),
            "{rendered}"
        );
        assert!(
            rendered.contains("pub fn keep_raw_body(mut self)"),
            "{rendered}"
        );
        assert!(
            rendered.contains("reading: support::BodyReading"),
            "{rendered}"
        );
        assert!(
            rendered.contains("self.reading.under(self.client.reading)"),
            "{rendered}"
        );
        // The decoder takes the settings as a value: no per-operation reading code.
        assert!(
            rendered.contains("support::decode_lenient(\n"),
            "{rendered}"
        );
        assert!(rendered.contains("reading,\n"), "{rendered}");
        // One binding for `listPets`, none for `ping`, whose response is handed back unread.
        assert_eq!(rendered.matches("let reading =").count(), 1, "{rendered}");
    }

    /// A declared credential header and the cookie header go through the helper that marks them
    /// sensitive; an ordinary header is set directly.
    #[test_util::test]
    fn credential_headers_are_sent_sensitive() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/me": {"get": {
                "operationId": "me",
                "parameters": [
                    {"name": "Authorization", "in": "header", "required": true,
                     "schema": {"type": "string"}},
                    {"name": "proxy-authorization", "in": "header", "schema": {"type": "string"}},
                    {"name": "X-Trace", "in": "header", "schema": {"type": "string"}},
                    {"name": "session", "in": "cookie", "schema": {"type": "string"}},
                ],
                "responses": {"204": {"description": "done"}},
            }}},
        }))?;
        assert_eq!(
            rendered.matches("support::sensitive_header(").count(),
            3,
            "{rendered}"
        );
        assert!(rendered.contains(r#""Authorization""#), "{rendered}");
        // Compared without whitespace, because the formatter decides where a call wraps.
        let compact: String = rendered.split_whitespace().collect();
        assert!(
            compact.contains(r#"request.header("X-Trace""#),
            "the ordinary header stays a plain one: {rendered}"
        );
        assert!(
            rendered.contains(r#"support::sensitive_header(request, "cookie""#),
            "{rendered}"
        );
    }

    /// A header `apiKey` scheme becomes one client setter, and only the operations that require
    /// it send through the held credentials, with their alternatives as a static list.
    #[test_util::test]
    fn an_api_key_scheme_is_held_by_the_client_and_sent_where_required() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "security": [{"key": []}],
            "components": {"securitySchemes": {
                "key": {"type": "apiKey", "in": "header", "name": "X-Api-Key",
                        "description": "The account key."},
                "tenant": {"type": "apiKey", "in": "header", "name": "X-Tenant"},
            }},
            "paths": {
                "/inherited": {"get": {"operationId": "inherited",
                    "responses": {"204": {"description": "done"}}}},
                "/either": {"get": {"operationId": "either",
                    "security": [{"key": [], "tenant": []}, {"tenant": []}],
                    "responses": {"204": {"description": "done"}}}},
                "/open": {"get": {"operationId": "open", "security": [],
                    "responses": {"204": {"description": "done"}}}},
            },
        }))?;
        assert!(
            rendered.contains("pub fn with_key(mut self, value: ::reqwest::header::HeaderValue)"),
            "{rendered}"
        );
        assert!(rendered.contains("pub fn with_tenant("), "{rendered}");
        assert!(rendered.contains("The account key."), "{rendered}");
        // Compared without whitespace, because the formatter decides where a list wraps.
        assert!(
            rendered.split_whitespace().collect::<String>().contains(
                "support::Credentials::new(&[support::Place::Header(\"X-Api-Key\"),\
                 support::Place::Header(\"X-Tenant\"),],)"
            ),
            "{rendered}"
        );
        // The document's requirement for `inherited`, the operation's own alternatives for
        // `either`, and a plain send for `open`, which requires nothing.
        // Compared without whitespace, because the formatter decides where a call wraps.
        let compact: String = rendered.split_whitespace().collect();
        assert!(
            compact.contains("credentials.send(request,&[&[0usize]])"),
            "{rendered}"
        );
        assert!(
            compact.contains("credentials.send(request,&[&[0usize,1usize],&[1usize]])"),
            "{rendered}"
        );
        assert_eq!(
            compact.matches("credentials.send(").count(),
            2,
            "{rendered}"
        );
        assert_eq!(
            compact.matches("request.send().await?").count(),
            1,
            "{rendered}"
        );
    }

    /// A description whose only schemes progeny does not send generates nothing for
    /// credentials.
    #[test_util::test]
    fn a_description_without_a_sendable_scheme_holds_no_credentials() {
        let rendered = files(
            json!({
                "openapi": "3.1.0",
                "components": {"securitySchemes": {
                    "digest": {"type": "http", "scheme": "digest"},
                    "tls": {"type": "mutualTLS"},
                }},
                "security": [{"digest": []}, {"tls": []}],
                "paths": {"/pets": {"get": {"operationId": "listPets",
                    "responses": {"204": {"description": "done"}}}}},
            }),
            &Config::default(),
        )?;
        for (path, source) in &rendered {
            assert!(!source.contains("Credentials"), "{path}: {source}");
            assert!(!source.contains("credentials"), "{path}: {source}");
        }
    }

    /// Each scheme type becomes a setter whose parameters follow where its credential goes,
    /// and a place the shipped credentials put it; requirements resolve the same way for all of
    /// them.
    #[test_util::test]
    fn every_scheme_type_is_held_and_placed() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "security": [{"bearer": []}],
            "components": {"securitySchemes": {
                "query": {"type": "apiKey", "in": "query", "name": "api_key"},
                "cookie": {"type": "apiKey", "in": "cookie", "name": "session"},
                "bearer": {"type": "http", "scheme": "Bearer", "bearerFormat": "JWT"},
                "basic": {"type": "http", "scheme": "basic"},
                "oauth": {"type": "oauth2", "flows": {"clientCredentials": {
                    "tokenUrl": "https://example.invalid/token",
                    "scopes": {"pets:read": "read", "pets:write": "write"}}}},
                "oidc": {"type": "openIdConnect",
                         "openIdConnectUrl": "https://example.invalid/.well-known"},
            }},
            "paths": {
                "/inherited": {"get": {"operationId": "inherited",
                    "responses": {"204": {"description": "done"}}}},
                "/either": {"get": {"operationId": "either",
                    "security": [{"query": [], "cookie": []}, {"basic": []}, {}],
                    "responses": {"204": {"description": "done"}}}},
                "/scoped": {"get": {"operationId": "scoped",
                    "security": [{"oauth": ["pets:read"]}, {"oidc": []}],
                    "responses": {"204": {"description": "done"}}}},
                "/open": {"get": {"operationId": "open", "security": [],
                    "responses": {"204": {"description": "done"}}}},
            },
        }))?;
        // Compared without whitespace, because the formatter decides where a call wraps.
        let compact: String = rendered.split_whitespace().collect();
        for setter in [
            "pubfnwith_query(mutself,value:implInto<String>)->Self",
            "pubfnwith_cookie(mutself,value:implInto<String>)->Self",
            "pubfnwith_bearer(mutself,token:::reqwest::header::HeaderValue)->Self",
            "pubfnwith_basic(mutself,username:&str,password:&str)->Self",
            "pubfnwith_oauth(mutself,token:::reqwest::header::HeaderValue)->Self",
            "pubfnwith_oidc(mutself,token:::reqwest::header::HeaderValue)->Self",
        ] {
            assert!(compact.contains(setter), "{setter}: {rendered}");
        }
        // Schemes are numbered in key order: basic, bearer, cookie, oauth, oidc, query.
        let places = "support::Place::Authorization,support::Place::Authorization,\
                      support::Place::Cookie(\"session\"),support::Place::Authorization,\
                      support::Place::Authorization,support::Place::Query(\"api_key\")";
        assert!(compact.contains(places), "{rendered}");
        // The document's bearer for `inherited`; `query AND cookie`, then `basic`, with the
        // anonymous alternative dropped, for `either`; OAuth2, then OpenID Connect, for
        // `scoped`; and nothing for `open`.
        assert!(
            compact.contains("credentials.send(request,&[&[1usize]])"),
            "{rendered}"
        );
        assert!(
            compact.contains("credentials.send(request,&[&[2usize,5usize],&[0usize]])"),
            "{rendered}"
        );
        assert!(
            compact.contains("credentials.send(request,&[&[3usize],&[4usize]])"),
            "{rendered}"
        );
        assert_eq!(
            compact.matches("request.send().await?").count(),
            1,
            "{rendered}"
        );
        // Scopes are documented, and the URL's exposure is too.
        assert!(rendered.contains("`pets:read`, `pets:write`"), "{rendered}");
        assert!(
            rendered.contains("does not check that the token carries them"),
            "{rendered}"
        );
        assert!(
            rendered.contains("A URL cannot be marked sensitive."),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn an_allow_reserved_query_value_routes_around_reqwests_encoder() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/jump": {"get": {
                    "operationId": "jump",
                    "parameters": [
                        {"name": "to", "in": "query", "required": true,
                         "allowReserved": true, "schema": {"type": "string"}},
                        {"name": "tag", "in": "query", "schema": {"type": "string"}},
                    ],
                    "responses": {"204": {"description": "done"}},
                }},
            },
        });
        let rendered = client(document)?;
        // The reserved pair is appended to the URL itself; the ordinary one still goes through
        // `.query(...)`.
        assert!(
            rendered.contains("support::style::reserved_pair(name, value)"),
            "{rendered}"
        );
        assert!(rendered.contains("request.query(&query)"), "{rendered}");
    }

    #[test_util::test]
    fn an_unset_declared_accept_falls_back_to_what_the_arms_decode() {
        // The declared optional `Accept` parameter outranks the media types the arms decode only
        // when the caller sets it; unset, those still have to reach the wire. Suppressing on the
        // mere declaration would leave the server free to answer with a type nothing reads.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/preview": {"get": {
                    "operationId": "getPreview",
                    "parameters": [
                        {"name": "Accept", "in": "header", "schema": {"type": "string"}},
                    ],
                    "responses": {"200": {
                        "description": "ok",
                        "content": {
                            "application/json": {"schema": {"type": "object"}},
                            "image/jpeg": {"schema": {"type": "string", "format": "binary"}},
                        },
                    }},
                }},
            },
        });
        let config = Config {
            media_types: [(
                "/paths/~1preview/get/responses/200/content".to_owned(),
                "image/jpeg".to_owned(),
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let rendered = files(document, &config)?
            .get(camino::Utf8Path::new("src/client.rs"))
            .cloned()
            .unwrap_or_default();
        syn::parse_file(&rendered)?;
        assert!(rendered.contains("} else {"), "{rendered}");
        assert!(
            rendered.contains(r#""image/jpeg, */*;q=0.1""#),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_wrapped_multipart_body_still_gets_its_upload() {
        // A single-branch `oneOf` classifies as an alias of its target, and the target's key is
        // the one the struct lowers under. The retype has to follow the wrapper to that core:
        // keyed on the wrapper itself, the binary member silently stayed a text part.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/upload": {"post": {
                    "operationId": "upload",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {
                        "oneOf": [{"$ref": "#/components/schemas/UploadForm"}],
                    }}}},
                    "responses": {"204": {"description": "done"}},
                }},
            },
            "components": {"schemas": {
                "UploadForm": {"type": "object", "properties": {
                    "file": {"type": "string", "format": "binary"},
                }},
            }},
        });
        let rendered = types(document, &Config::default())?;
        assert!(
            rendered.contains("pub file: Option<super::support::Upload>"),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_wrapper_beside_a_direct_multipart_use_is_no_conflict() {
        // Both operations put the same schema on the same kind of wire — a multipart request
        // body. Seeding the wrapper's children marked the target as reachable from a foreign
        // position, which would give the direct use a second type for a wire that does not
        // exist.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/upload-direct": {"post": {
                    "operationId": "uploadDirect",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {"$ref": "#/components/schemas/Form"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
                "/upload-wrapped": {"post": {
                    "operationId": "uploadWrapped",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {
                        "oneOf": [{"$ref": "#/components/schemas/Form"}],
                    }}}},
                    "responses": {"204": {"description": "done"}},
                }},
            },
            "components": {"schemas": {
                "Form": {"type": "object", "properties": {
                    "file": {"type": "string", "format": "binary"},
                }},
            }},
        });
        let mut ctx = Ctx::new();
        let config = Config::default();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, &config, &mut ctx)?;
        let api = crate::api::build(&resolved, &shapes, &contracts, &config, &mut ctx)?;
        let rendered = super::run(&contracts, &api, &config)
            .get(camino::Utf8Path::new("src/types.rs"))
            .cloned()
            .unwrap_or_default();
        assert!(
            rendered.contains("pub file: Option<super::support::Upload>"),
            "{rendered}"
        );
        // One type holds the upload for both, with no multipart form beside it.
        assert!(!rendered.contains("FormMultipart"), "{rendered}");
    }

    #[test_util::test]
    fn a_named_binary_alias_member_is_still_a_file_part() {
        // The member's `$ref` lands on a named component, so its lowered type is the
        // component's bare name. The file-part decision is the shape's: judged on the type
        // alone, the part silently became UTF-8 text.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/upload": {"post": {
                    "operationId": "upload",
                    "requestBody": {"content": {"multipart/form-data": {"schema": {"$ref": "#/components/schemas/Form"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
            },
            "components": {"schemas": {
                "Form": {"type": "object", "properties": {
                    "file": {"$ref": "#/components/schemas/BinaryFile"},
                }},
                "BinaryFile": {"type": "string", "format": "binary"},
            }},
        });
        let rendered = types(document, &Config::default())?;
        assert!(
            rendered.contains("pub file: Option<super::support::Upload>"),
            "{rendered}"
        );
    }

    /// The carried style is hand-written under *both* serde configurations: no derive encoding
    /// reads a tag it leaves in the payload, so `DeriveAlways` has nothing to offer this kind.
    #[test_util::test]
    fn a_union_that_cannot_consume_its_tag_renders_a_carried_tag_enum() {
        let document = with_schemas(json!({
            "A": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "B": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
            "Either": {
                "oneOf": [
                    {"$ref": "#/components/schemas/A"},
                    {"$ref": "#/components/schemas/B"},
                ],
                "discriminator": {"propertyName": "kind"},
            },
            // The use that keeps `kind` on `A`, and the tag on the variants.
            "Holder": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}}},
        }));
        for config in [Config::default(), derive_mode()] {
            let rendered = types(document.clone(), &config)?;
            assert!(rendered.contains("pub enum Either {"), "{rendered}");
            // Dispatch reads the tag and replays the payload; the enum item itself carries no
            // serde surface at all.
            assert!(rendered.contains("support::dispatch"), "{rendered}");
            assert!(
                rendered.contains(r#"const TAG: &str = "kind";"#),
                "{rendered}"
            );
            assert!(
                rendered.contains(r#"const VARIANTS: &[&str] = &["A", "B"];"#),
                "{rendered}"
            );
            assert!(!rendered.contains("serde(tag"), "{rendered}");
            assert!(!rendered.contains("serde(untagged)"), "{rendered}");
            // The variant type keeps the member the tag rides in.
            assert!(rendered.contains("pub kind: Option<String>"), "{rendered}");
        }
    }

    /// A union whose branches name themselves with an alias before the variants a missing or
    /// `null` tag names, so a route is a position in the flattened list of spellings rather than
    /// a variant's index.
    #[test_util::test]
    fn a_routed_carried_tag_enum_looks_its_routes_up_among_every_spelling() {
        let tool = |kind: Value, required: Value| {
            json!({
                "type": "object",
                "required": required,
                "properties": {"type": kind, "name": {"type": "string"}},
            })
        };
        let strict = with_schemas(json!({
            "Search": tool(json!({"enum": ["search_v2", "search"]}), json!(["type"])),
            "Custom": tool(json!({"const": "custom"}), json!([])),
            "Nullish": tool(json!({"enum": ["nullish", null]}), json!(["type"])),
            "Bash": tool(json!({"const": "bash"}), json!(["type"])),
            "Tool": {"oneOf": [
                {"$ref": "#/components/schemas/Search"},
                {"$ref": "#/components/schemas/Custom"},
                {"$ref": "#/components/schemas/Nullish"},
                {"$ref": "#/components/schemas/Bash"},
            ]},
        }));
        // A response that returns the union, so its read form's lenient decoder routes too.
        let mut lenient = strict.clone();
        lenient["paths"] = json!({"/tools": {"get": {"responses": {"200": {
            "description": "a tool",
            "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Tool"}}},
        }}}}});
        let documents = [(strict, "payload"), (lenient, ")? {")];
        for ((document, after), config) in documents.iter().flat_map(|document| {
            [Config::default(), derive_mode()].map(|config| (document, config))
        }) {
            let rendered = types(document.clone(), &config)?;
            // Compared with the whitespace collapsed, because long calls and lists are printed
            // one item per line.
            let flat = rendered.split_whitespace().collect::<Vec<_>>().join(" ");
            // Every spelling, each variant's written one first.
            assert!(
                flat.contains(r#""search_v2", "search", "custom", "nullish", "bash""#),
                "{rendered}"
            );
            // A missing tag is `Custom`, at position 2, and a `null` one `Nullish`, at 3, for the
            // strict decoder and the lenient one alike.
            assert!(
                flat.contains(&format!(
                    "TAG, VARIANTS, Some(2usize), Some(3usize), {after}"
                )),
                "{rendered}"
            );
            // Both spellings of the search tool read as it.
            assert!(flat.contains("0usize..=1usize"), "{rendered}");
            // Only the variants named more than one way keep their payload's own tag, so the
            // plain one still writes its tag first.
            assert!(
                flat.contains(r#"names: &["search_v2", "search"],"#),
                "{rendered}"
            );
            assert!(
                flat.contains(r#"serialize_carried( value, "type", "bash", serializer"#)
                    || flat.contains(r#"serialize_carried(value, "type", "bash", serializer"#),
                "{rendered}"
            );
        }
    }

    /// A union whose variants share a value of the member they carry lists the value once per
    /// variant, tries those variants in turn in both decoders, and names them after their types.
    #[test_util::test]
    fn a_carried_tag_enum_whose_variants_share_a_value_tries_each_of_them() {
        // Only `type` is required, so by shape alone `Choice` would read `{"type": "number"}`.
        let closed = |kind: &[&str], member: &str| {
            json!({
                "type": "object", "additionalProperties": false, "required": ["type"],
                "properties": {
                    "type": {"type": "string", "enum": kind},
                    member: {"type": "string"},
                },
            })
        };
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let mut document = with_schemas(json!({
            "Choice": closed(&["string"], "option"),
            "Text": closed(&["string"], "format"),
            "Number": closed(&["number", "integer"], "unit"),
            "Field": {"anyOf": [reference("Choice"), reference("Text"), reference("Number")]},
        }));
        // A response that returns the union, so its read form's lenient decoder is rendered too.
        document["paths"] = json!({"/field": {"get": {"responses": {"200": {
            "description": "a field",
            "content": {"application/json": {"schema": reference("Field")}},
        }}}}});
        let strict = |config: Config| Config {
            decoding: crate::config::Decoding::Strict,
            ..config
        };
        // The lenient decoder probes each choice in turn, and the strict one dispatches.
        for (config, decoder) in [
            (Config::default(), "lenient::tag_choices("),
            (derive_mode(), "lenient::tag_choices("),
            (strict(Config::default()), "support::dispatch("),
            (strict(derive_mode()), "support::dispatch("),
        ] {
            let rendered = types(document.clone(), &config)?;
            let flat = rendered.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                flat.contains(r#"&["string", "string", "number", "integer"]"#),
                "{rendered}"
            );
            for variant in [
                "Choice(Box<Choice>)",
                "Text(Box<Text>)",
                "Number(Box<Number>)",
            ] {
                assert!(flat.contains(variant), "{variant}: {rendered}");
            }
            assert!(flat.contains(decoder), "{decoder}: {rendered}");
        }
    }

    /// A lenient union probes each candidate as the type its variant boxes and boxes only the one
    /// it keeps, so a candidate the payload fails strictly costs no allocation.
    /// `Pet` is told apart by shape and `Field`'s variants share a tag value, the two ways a union
    /// probes.
    #[test_util::test]
    fn a_lenient_probe_boxes_only_the_variant_it_keeps() {
        let reference = |name: &str| json!({"$ref": format!("#/components/schemas/{name}")});
        let tagged = |kind: &[&str], member: &str| {
            json!({
                "type": "object", "additionalProperties": false, "required": ["type"],
                "properties": {
                    "type": {"type": "string", "enum": kind},
                    member: {"type": "string"},
                },
            })
        };
        let mut document = with_schemas(json!({
            "Cat": {"type": "object", "required": ["name", "meow"], "properties": {
                "name": {"type": "string"},
                "meow": {"type": "string"},
            }},
            "Dog": {"type": "object", "required": ["name", "bark"], "properties": {
                "name": {"type": "string"},
                "bark": {"type": "integer"},
            }},
            "Pet": {"anyOf": [reference("Cat"), reference("Dog")]},
            "Choice": tagged(&["string"], "option"),
            "Text": tagged(&["string"], "format"),
            "Number": tagged(&["number"], "unit"),
            "Field": {"anyOf": [reference("Choice"), reference("Text"), reference("Number")]},
            "Holder": {"type": "object", "properties": {
                "pet": reference("Pet"),
                "field": reference("Field"),
            }},
        }));
        document["paths"] = json!({"/holder": {"get": {"responses": {"200": {
            "description": "a holder",
            "content": {"application/json": {"schema": reference("Holder")}},
        }}}}});
        let rendered = types(document, &Config::default())?;
        let flat = squeezed(&rendered);
        // Every probe reads the unboxed type, and each variant boxes the value its probe kept.
        assert!(!flat.contains("probe::<Box<"), "{rendered}");
        for name in ["Cat", "Dog", "Choice", "Text", "Number"] {
            assert!(
                flat.contains(&format!("Self::{name}(Box::new(value))")),
                "{name}: {rendered}"
            );
        }
    }

    /// Two tagged unions that agree on everything but the bytes their tags read are two types.
    ///
    /// The trap is that a Rust variant name is a *normalization* of the tag value — `a-cat` and
    /// `aCat` both name an `ACat` — so an identity built from names and types alone calls these
    /// unions equal, merges them, and hands one document position the other's wire bytes. The tag
    /// values are part of the dedup fingerprint precisely so this cannot happen.
    #[test_util::test]
    fn two_tagged_unions_that_differ_only_in_their_tag_bytes_stay_two_types() {
        let body = |mapping: Value| {
            json!({"post": {
                "requestBody": {"content": {"application/json": {"schema": {
                    "oneOf": [
                        {"$ref": "#/components/schemas/Cat"},
                        {"$ref": "#/components/schemas/Dog"},
                    ],
                    "discriminator": {"propertyName": "kind", "mapping": mapping},
                }}}},
                "responses": {"204": {"description": "done"}},
            }})
        };
        let rendered = types(
            json!({
                "openapi": "3.1.0",
                "components": {"schemas": {
                    "Cat": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
                    "Dog": {"type": "object", "properties": {"kind": {"type": "string"}, "shared": {"type": "string"}}},
                }},
                "paths": {
                    "/one": body(json!({
                        "a-cat": "#/components/schemas/Cat",
                        "a-dog": "#/components/schemas/Dog",
                    })),
                    "/two": body(json!({
                        "aCat": "#/components/schemas/Cat",
                        "aDog": "#/components/schemas/Dog",
                    })),
                },
            }),
            &derive_mode(),
        )?;
        assert_eq!(
            rendered.matches(r#"#[serde(tag = "kind")]"#).count(),
            2,
            "{}",
            indoc::formatdoc! {"
                the two unions merged:
                {rendered}"
            }
        );
        // Each position keeps the exact bytes its own mapping declared.
        assert!(
            rendered.contains(r#"#[serde(rename = "a-cat")]"#),
            "{rendered}"
        );
        assert!(
            rendered.contains(r#"#[serde(rename = "aCat")]"#),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_declared_default_is_documented_rather_than_applied_on_the_way_in() {
        let rendered = types(
            with_schemas(json!({
                "Options": {
                    "type": "object",
                    "properties": {
                        "limit": {"type": "integer", "default": 20},
                        "name": {"type": "string", "default": "unnamed"},
                    },
                },
            })),
            &Config::default(),
        )?;
        // `#[serde(default = "…")]` would fill the member in on the way *in*, and it would then be
        // written on the way *out* — turning "the caller said nothing" into "the caller said 20" on
        // every request. The payload gate caught exactly that over the corpus.
        assert!(!rendered.contains("default = "), "{rendered}");
        assert!(!rendered.contains("fn default_options_limit"), "{rendered}");
        // Nothing is lost quietly: the server's assumption is stated where a reader will find it.
        assert!(
            rendered.contains("The server assumes `20` when this member is absent."),
            "{rendered}"
        );
        assert!(
            rendered.contains(r#"The server assumes `"unnamed"` when this member is absent."#),
            "{rendered}"
        );
        // And an absent member still deserializes, because every optional field is an `Option`.
        assert!(rendered.contains("pub limit: Option<i64>"), "{rendered}");
    }

    #[test_util::test]
    fn the_hand_written_strategy_leaves_no_serde_attributes_behind() {
        // Attributes are helper attributes of the serde derive macros: with no derive on the item
        // they do not even resolve, so leaving one behind would not compile.
        let config = Config {
            serde_impl: SerdeImpl::HandWrittenWhereEligible,
            ..Config::default()
        };
        let rendered = types(
            with_schemas(json!({
                "Pet": {"type": "object", "properties": {"petName": {"type": "string"}}},
            })),
            &config,
        )?;
        assert!(!rendered.contains("#[serde("), "{rendered}");
        assert!(!rendered.contains("#[derive(serde::"), "{rendered}");
        assert!(
            rendered.contains("pub pet_name: Option<String>"),
            "{rendered}"
        );
        // Two function bodies per type, calling into the machinery that lives once per crate.
        assert!(
            rendered.contains("impl<'de> serde::Deserialize<'de> for Pet"),
            "{rendered}"
        );
        assert!(
            rendered.contains("impl serde::Serialize for Pet"),
            "{rendered}"
        );
        assert!(
            rendered.contains("super::support::BufferVisitor"),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn crate_mode_and_module_mode_render_the_same_types() {
        let document = with_schemas(json!({
            "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
        }));
        let as_crate = types(document.clone(), &Config::default())?;
        let module = Config {
            packaging: Packaging::Module,
            ..Config::default()
        };
        let mut ctx = Ctx::new();
        let normalized = normalize::normalize(document, &mut ctx)?;
        let parsed = doc_parse::document(normalized, &mut ctx);
        let resolved = resolve::resolve(parsed, &mut ctx);
        let shapes = shape::classify(&resolved, crate::config::IntegerWidth::Wide, &mut ctx);
        let contracts = contract::build(&resolved, &shapes, &module, &mut ctx)?;
        let api = crate::api::build(&resolved, &shapes, &contracts, &module, &mut ctx)?;
        let files = super::run(&contracts, &api, &module);
        assert_eq!(files.len(), 1);
        let nested = files
            .get(camino::Utf8Path::new("progeny.rs"))
            .cloned()
            .unwrap_or_default();
        assert!(nested.contains("pub mod types"), "{nested}");
        // The same struct, indented into a module: one renderer behind both packagings.
        assert!(nested.contains("pub struct Pet"), "{nested}");
        assert!(as_crate.contains("pub struct Pet"), "{as_crate}");
        // The file is `include!`d, and an inner attribute expanded from a macro annotates nothing
        // it is allowed to — so the notice that the file is generated is a line comment, and
        // nothing above the first item is inner. Inner attributes *inside* the nested modules are
        // fine and the support module carries one.
        let preamble = nested.split("pub mod").next().unwrap_or_default();
        assert_eq!(
            preamble,
            indoc::indoc! {r#"
                // Generated by progeny. Edits are overwritten on the next run.
                //
                // The crate that includes this file declares what it uses:
                //
                // [dependencies]
                // serde = { version = "1.0.164", features = ["derive"] }
                // serde_json = "1"
            "#}
        );
    }

    /// The module names the same crates as the crate packaging does, at the same versions, and as
    /// plain dependencies, because the including crate has no features that would gate them.
    #[test_util::test]
    fn the_module_says_which_dependencies_it_needs() {
        let tables = |packaging| -> eyre::Result<toml::Table> {
            let config = Config {
                packaging,
                pagination: [(
                    "list_pets".to_owned(),
                    crate::config::Pagination {
                        cursor_param: "cursor".to_owned(),
                        next_cursor: "next".to_owned(),
                        items: "items".to_owned(),
                    },
                )]
                .into(),
                ..Config::default()
            };
            let rendered = files(read_forms_document(), &config)?;
            let manifest = match packaging {
                Packaging::Module => {
                    let module = &rendered[camino::Utf8Path::new("progeny.rs")];
                    let comment = module.lines().map_while(|line| line.strip_prefix("//"));
                    comment
                        .skip_while(|line| !line.starts_with(" ["))
                        .collect::<Vec<_>>()
                        .join("\n")
                }
                _ => rendered[camino::Utf8Path::new("Cargo.toml")].clone(),
            };
            Ok(toml::from_str(&manifest)?)
        };
        let of_module = tables(Packaging::Module)?;
        let mut of_crate = tables(Packaging::Crate)?;
        assert!(!of_module.contains_key("features"), "{of_module}");
        let dependencies = of_crate["dependencies"]
            .as_table_mut()
            .ok_or_eyre("the crate has dependencies")?;
        for (name, dependency) in dependencies.iter_mut() {
            let Some(settings) = dependency.as_table_mut() else {
                continue;
            };
            settings.remove("optional");
            // The crate forwards these as features of its own.
            if name == "reqwest" {
                settings.remove("default-features");
            }
            if settings.len() == 1 {
                *dependency = settings["version"].clone();
            }
        }
        assert_eq!(of_module["dependencies"], of_crate["dependencies"]);
    }

    #[test_util::test]
    fn a_path_parameter_is_a_plain_field_filled_into_the_url() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets/{petId}": {"get": {
                "operationId": "showPetById",
                "parameters": [{"name": "petId", "in": "path", "required": true, "schema": {"type": "string"}}],
                "responses": {"200": {"description": "ok"}},
            }}},
        }))?;
        assert!(
            rendered.contains("pub fn show_pet_by_id(&self, params: ShowPetByIdParams)"),
            "{rendered}"
        );
        assert!(
            rendered.contains("pub struct ShowPetByIdRequest<'a>"),
            "{rendered}"
        );
        // Required, so a plain field — never an `Option`, never a check at `send`.
        assert!(rendered.contains("pub pet_id: String"), "{rendered}");
        // The separator, the literal segment, the separator, the variable.
        assert!(rendered.contains(r"url.push('/')"), "{rendered}");
        assert!(rendered.contains(r#"url.push_str("pets")"#), "{rendered}");
        assert!(
            rendered.contains("support::style::path_segment"),
            "{rendered}"
        );
        assert!(
            rendered.contains("let value = &self.params.pet_id;"),
            "{rendered}"
        );
        // Whatever the description requires existed when the params struct was built, so nothing
        // in the client can refuse at runtime.
        assert!(!rendered.contains("Unset"), "{rendered}");
    }

    #[test_util::test]
    fn an_optional_input_is_an_option_field_and_a_required_body_a_plain_one() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"post": {
                "operationId": "createPet",
                "parameters": [{"name": "verbose", "in": "query", "schema": {"type": "boolean"}}],
                "requestBody": {"required": true, "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Pet"}}}},
                "responses": {"200": {"description": "ok"}},
            }}},
            "components": {"schemas": {"Pet": {"type": "object", "properties": {"name": {"type": "string"}}}}},
        }))?;
        assert!(
            rendered.contains("pub verbose: ::std::option::Option<bool>"),
            "{rendered}"
        );
        assert!(
            rendered.contains("pub body: super::types::Pet"),
            "{rendered}"
        );
        // A required body reads directly; only an optional input contributes conditionally.
        assert!(
            rendered.contains("let body = &self.params.body;"),
            "{rendered}"
        );
        assert!(
            rendered.contains("if let ::std::option::Option::Some(value) = &self.params.verbose"),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_body_the_document_does_not_require_is_an_option_field() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"post": {
                "operationId": "createPet",
                "requestBody": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Pet"}}}},
                "responses": {"200": {"description": "ok"}},
            }}},
            "components": {"schemas": {"Pet": {"type": "object", "properties": {"name": {"type": "string"}}}}},
        }))?;
        assert!(
            rendered.contains("pub body: ::std::option::Option<super::types::Pet>"),
            "{rendered}"
        );
        assert!(
            rendered.contains("if let ::std::option::Option::Some(body) = &self.params.body"),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn an_operation_with_no_input_takes_no_params_struct() {
        // An accessor with no argument states "no input" better than an empty literal would, and
        // gaining a first input still changes the accessor's signature, so drift stays a compile
        // error at every call site.
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {"200": {"description": "ok"}},
            }}},
        }))?;
        assert!(
            rendered.contains("pub fn list_pets(&self) -> ListPetsRequest<'_>"),
            "{rendered}"
        );
        assert!(!rendered.contains("ListPetsParams"), "{rendered}");
    }

    #[test_util::test]
    fn an_undeclared_header_rides_the_request_and_replaces_a_declared_one() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {"200": {"description": "ok"}},
            }}},
        }))?;
        assert!(
            rendered.contains(
                "pub fn header(
        mut self,
        name: ::reqwest::header::HeaderName,
        value: ::reqwest::header::HeaderValue,
    ) -> Self"
            ),
            "{rendered}"
        );
        assert!(
            rendered.contains("request = request.headers(self.headers)"),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_deprecated_parameter_on_a_live_operation_does_not_warn_at_the_call_site() {
        // Every literal is obliged to name every params field, so a field-level `#[deprecated]`
        // would warn at call sites that cannot avoid it — and inside the generated `send` itself.
        // The deprecation rides the field's prose instead.
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/artists": {"get": {
                "operationId": "getArtists",
                "parameters": [{"name": "limit", "in": "query", "deprecated": true, "schema": {"type": "integer"}}],
                "responses": {"200": {"description": "ok"}},
            }}},
        }))?;
        assert!(
            rendered.contains(" Deprecated. Sent as the `limit` query parameter."),
            "{rendered}"
        );
        assert!(!rendered.contains("#[deprecated]"), "{rendered}");
        assert!(!rendered.contains("expect(deprecated"), "{rendered}");
    }

    #[test_util::test]
    fn a_vendor_json_media_type_is_the_content_type_the_wire_carries() {
        // reqwest's `json` writes `application/json` only when the header is absent, so a
        // `+json` structured-syntax position must set its declared spelling first — a variant
        // method whose whole point is the other media type must not send the family default.
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/things": {"post": {
                "operationId": "createThing",
                "requestBody": {"required": true, "content": {
                    "application/vnd.example.2024-01-01+json": {"schema": {"type": "object", "properties": {"name": {"type": "string"}}}},
                }},
                "responses": {"204": {"description": "done"}},
            }}},
        }))?;
        assert!(
            rendered.contains(r#""application/vnd.example.2024-01-01+json","#),
            "{rendered}"
        );
        assert!(rendered.contains(".json(body)"), "{rendered}");
        // And a plain `application/json` position keeps the bare call.
        let plain = client(json!({
            "openapi": "3.1.0",
            "paths": {"/things": {"post": {
                "operationId": "createThing",
                "requestBody": {"required": true, "content": {
                    "application/json": {"schema": {"type": "object", "properties": {"name": {"type": "string"}}}},
                }},
                "responses": {"204": {"description": "done"}},
            }}},
        }))?;
        assert!(!plain.contains("CONTENT_TYPE"), "{plain}");
    }

    #[test_util::test]
    fn a_paginated_stream_assigns_the_cursor_the_field_actually_has() {
        // The one rendering of `stream()` nothing else compiles: no corpus configuration
        // declares pagination, so this parses the emitted client and pins the assignment for
        // every optionality the cursor parameter can have.
        let paged = |cursor: Value| {
            json!({
                "openapi": "3.1.0",
                "paths": {"/items": {"get": {
                    "operationId": "listItems",
                    "parameters": [cursor],
                    "responses": {"200": {"description": "a page", "content": {"application/json": {"schema": {
                        "type": "object",
                        "required": ["items"],
                        "properties": {
                            "items": {"type": "array", "items": {"type": "string"}},
                            "next_cursor": {"type": "string"},
                        },
                    }}}}},
                }}},
            })
        };
        let config = Config {
            pagination: [(
                "list_items".to_owned(),
                crate::config::Pagination {
                    cursor_param: "cursor".to_owned(),
                    next_cursor: "next_cursor".to_owned(),
                    items: "items".to_owned(),
                },
            )]
            .into(),
            ..Config::default()
        };
        let rendered = |cursor: Value| -> eyre::Result<String> {
            let rendered = files(paged(cursor), &config)?
                .get(camino::Utf8Path::new("src/client.rs"))
                .cloned()
                .unwrap_or_default();
            syn::parse_file(&rendered)?;
            Ok(rendered)
        };

        let optional =
            rendered(json!({"name": "cursor", "in": "query", "schema": {"type": "string"}}))?;
        assert!(
            optional.contains("page_request.params.cursor = ::std::option::Option::Some(cursor);"),
            "{optional}"
        );

        let required = rendered(
            json!({"name": "cursor", "in": "query", "required": true, "schema": {"type": "string"}}),
        )?;
        assert!(
            required.contains("page_request.params.cursor = cursor;"),
            "{required}"
        );

        // Required but nullable: the field keeps the type's own `Option`, so the assignment
        // restores exactly one layer.
        let nullable = rendered(json!({
            "name": "cursor", "in": "query", "required": true,
            "schema": {"type": ["string", "null"]},
        }))?;
        assert!(
            nullable.contains("page_request.params.cursor = ::std::option::Option::Some(cursor);"),
            "{nullable}"
        );
        // Text always says something, so nothing has to be left out.
        let compact: String = nullable.split_whitespace().collect();
        assert!(!compact.contains("next.filter"), "{nullable}");
    }

    /// An empty list is written as no parameter, which asks for the first page again, so the
    /// stream ends there.
    #[test_util::test]
    fn a_paginated_stream_ends_at_a_cursor_that_is_written_as_nothing() {
        let list = json!({"type": "array", "items": {"type": "string"}});
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/orders": {"get": {
                "operationId": "listOrders",
                "parameters": [{"name": "after", "in": "query", "schema": list}],
                "responses": {"200": {"description": "a page", "content": {"application/json": {
                    "schema": {"type": "object", "properties": {"orders": list, "next": list}},
                }}}},
            }}},
        });
        let pagination = crate::config::Pagination {
            cursor_param: "after".to_owned(),
            next_cursor: "next".to_owned(),
            items: "orders".to_owned(),
        };
        let config = Config {
            pagination: [("list_orders".to_owned(), pagination)].into(),
            ..Config::default()
        };
        let files = files(document, &config)?;
        let client = files.get(camino::Utf8Path::new("src/client.rs"));
        let client = client.ok_or_eyre("a client")?;
        syn::parse_file(client)?;
        // The function that writes the parameter decides, and what it decides on goes on.
        let compact: String = client.split_whitespace().collect();
        let kept = concat!(
            "letnext=next.filter(|value|{",
            "letvalue=::serde_json::to_value(value).unwrap_or(::serde_json::Value::Null);",
            r#"!support::style::query_pairs("after",&value,support::style::Style::Form,true,)"#,
            ".is_empty()});",
            "letstate=next.map(",
        );
        assert!(compact.contains(kept), "{client}");
    }

    #[test_util::test]
    fn an_upload_forces_the_support_module_whatever_the_serde_strategy() {
        // Under `derive-always` with no carried-tag union, no hand-written serde needs the
        // support module — but a multipart binary member spells `super::support::Upload` in the
        // types, so the module must ship anyway, in both packagings, publicly enough for a
        // consumer to construct the field.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/dokumente": {"post": {
                "operationId": "uploadDocument",
                "requestBody": {"required": true, "content": {"multipart/form-data": {"schema": {
                    "type": "object",
                    "properties": {"file": {"type": "string", "format": "binary"}},
                }}}},
                "responses": {"201": {"description": "made"}},
            }}},
        });
        let config = Config {
            packaging: Packaging::Workspace,
            serde_impl: crate::config::SerdeImpl::DeriveAlways,
            ..Config::default()
        };
        let generated = files(document.clone(), &config)?;
        let lib = generated
            .get(camino::Utf8Path::new("api-types/src/lib.rs"))
            .cloned()
            .unwrap_or_default();
        assert!(lib.contains("pub mod support;"), "{lib}");
        assert!(
            generated.contains_key(camino::Utf8Path::new("api-types/src/support.rs")),
            "the types crate ships the module its types name"
        );

        let types_only = Config {
            emit: crate::config::Emit {
                types: true,
                client: false,
                server: false,
            },
            serde_impl: crate::config::SerdeImpl::DeriveAlways,
            ..Config::default()
        };
        let generated = files(document, &types_only)?;
        assert!(
            generated.contains_key(camino::Utf8Path::new("src/support.rs")),
            "{:?}",
            generated.keys().collect::<Vec<_>>()
        );
    }

    #[test_util::test]
    fn a_named_type_is_qualified_wherever_it_is_not_the_types_module() {
        // A schema called `Error`: unqualified, this renders `Error<Error>` whose two `Error`s are
        // different types — the support module's and this one — and it compiles.
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {
                    "200": {"description": "ok", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Pet"}}}},
                    "404": {"description": "gone", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Error"}}}},
                },
            }}},
            "components": {"schemas": {
                "Pet": {"type": "object", "properties": {"name": {"type": "string"}}},
                "Error": {"type": "object", "properties": {"message": {"type": "string"}}},
            }},
        }))?;
        // Both are response-only, so both are read forms and live in `read`.
        assert!(
            rendered.contains("ResponseValue<super::types::read::Pet>"),
            "{rendered}"
        );
        assert!(
            rendered.contains("Error<super::types::read::Error>"),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn several_declared_failures_become_an_enum_and_one_does_not() {
        let two = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {
                    "200": {"description": "ok"},
                    "404": {"description": "gone"},
                    "429": {"description": "slow down", "content": {"application/json": {"schema": {"type": "string"}}}},
                },
            }}},
        }))?;
        assert!(two.contains("pub enum ListPetsError"), "{two}");
        assert!(two.contains("NotFound(())"), "{two}");
        assert!(two.contains("TooManyRequests(Box<String>)"), "{two}");

        // One failure needs no enum: its payload type is the error type.
        let one = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {
                    "200": {"description": "ok"},
                    "404": {"description": "gone", "content": {"application/json": {"schema": {"type": "string"}}}},
                },
            }}},
        }))?;
        assert!(!one.contains("pub enum ListPetsError"), "{one}");
        assert!(one.contains("Error<String>"), "{one}");
    }

    #[test_util::test]
    fn a_range_lower_bound_expects_only_the_overlap_clippy_reports() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {
                    "200": {"description": "ok"},
                    "400": {"description": "specific client error"},
                    "4XX": {"description": "other client error"},
                },
            }}},
        }))?;
        assert!(
            rendered.contains("clippy::match_overlapping_arm")
                && rendered.contains(
                    r#"reason = "OpenAPI gives an exact status precedence over its declared status range""#
                ),
            "{rendered}"
        );

        let interior = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {
                    "200": {"description": "ok"},
                    "404": {"description": "specific client error"},
                    "4XX": {"description": "other client error"},
                },
            }}},
        }))?;
        assert!(
            !interior.contains("clippy::match_overlapping_arm"),
            "{interior}"
        );
    }

    /// A ranged arm's variant carries the status the handler answers with, which has to fall in
    /// the range; an exact arm's variant does not.
    #[test_util::test]
    fn a_ranged_response_is_answered_with_the_status_the_handler_chose() {
        let generated = files(
            json!({
                "openapi": "3.1.0",
                "paths": {"/pets": {"get": {
                    "operationId": "listPets",
                    "responses": {
                        "200": {"description": "ok"},
                        "400": {"description": "bad request"},
                        "4XX": {"description": "other client error"},
                    },
                }}},
            }),
            &Config::default(),
        )?;
        let server = generated
            .get(camino::Utf8Path::new("src/server.rs"))
            .ok_or_eyre("a server")?;
        let flat: String = server.split_whitespace().collect();
        assert!(
            flat.contains("Status4xx{status:::std::primitive::u16,"),
            "{server}"
        );
        // A code with its own exact arm is that arm's, not the range's.
        assert!(
            flat.contains("Self::Status4xx{status,headers}=>{ifstatus/100!=4u16||status==400u16"),
            "{server}"
        );
        assert!(flat.contains("Self::Ok{headers}=>"), "{server}");
    }

    /// The server module of one operation whose arms declare headers of several kinds, and one
    /// arm of each shape: a body, no body, a range and a `default`.
    fn headers_server() -> eyre::Result<String> {
        let generated = files(
            json!({
                "openapi": "3.1.0",
                "paths": {"/analyses": {"post": {
                    "operationId": "createAnalysis",
                    "responses": {
                        "202": {
                            "description": "accepted",
                            "headers": {
                                "Location": {"required": true, "schema": {"type": "string"}},
                                "Retry-After": {"schema": {"type": "integer"}},
                                "X-Shape": {"content": {"application/json": {"schema": {
                                    "type": "object",
                                    "properties": {"side": {"type": "integer"}},
                                }}}},
                                "X-Old": {"deprecated": true, "schema": {"type": "string"}},
                                "Content-Type": {"schema": {"type": "string"}},
                            },
                            "content": {"application/json": {"schema": {"type": "object"}}},
                        },
                        "204": {
                            "description": "nothing",
                            "headers": {"X-Outcome": {"schema": {"type": "string"}}},
                        },
                        "4XX": {"description": "client error"},
                        "default": {
                            "description": "else",
                            "content": {"application/json": {"schema": {"type": "object"}}},
                        },
                    },
                }}},
            }),
            &Config::default(),
        )?;
        let types = generated
            .get(camino::Utf8Path::new("src/types.rs"))
            .ok_or_eyre("the types")?;
        // The types a workspace's shared crate would ship name no HTTP crate: groups are the
        // server's.
        assert!(!types.contains("Headers"), "{types}");
        Ok(generated
            .get(camino::Utf8Path::new("src/server.rs"))
            .ok_or_eyre("a server")?
            .clone())
    }

    /// An arm's declared headers become a group of optional typed fields beside `raw`, and the
    /// writer is handed each typed header by its wire name.
    /// A declared `Content-Type` is no field at all.
    #[test_util::test]
    fn declared_headers_become_a_group_on_their_arm() {
        let server = headers_server()?;
        let flat: String = server.split_whitespace().collect();

        // The group: optional typed fields, never `Content-Type`, and `raw`.
        assert!(
            flat.contains("#[derive(Debug,Clone,Default)]pubstructCreateAnalysisAcceptedHeaders{"),
            "{server}"
        );
        assert!(
            flat.contains("publocation:::std::option::Option<String>,"),
            "{server}"
        );
        assert!(
            flat.contains("pubretry_after:::std::option::Option<i64>,"),
            "{server}"
        );
        assert!(flat.contains("pubraw:::axum::http::HeaderMap,"), "{server}");
        assert!(!flat.contains("content_type"), "{server}");
        assert!(server.contains("The description requires it"), "{server}");

        // Each typed header is handed over by its wire name, a JSON document as its text, and a
        // deprecated one is written without a warning in the consumer's build.
        assert!(
            flat.contains(r#"headers.typed("Location",false,::serde_json::to_value(value));"#),
            "{server}"
        );
        assert!(
            flat.contains(
                r#"headers.typed("X-Shape",false,::serde_json::to_string(value).map(::serde_json::Value::String),);"#
            ),
            "{server}"
        );
        assert!(flat.contains("#[deprecated]pubx_old:"), "{server}");
        assert!(
            flat.contains("#[expect(deprecated,reason=")
                && flat.contains("fninto_response_headers"),
            "{server}"
        );
    }

    /// Every variant is a struct variant holding its arm's group, boxed as the body is, or a bare
    /// header map where the arm declares none, with no `body` where the arm declares no content,
    /// and its writer is handed the headers to attach after the body.
    #[test_util::test]
    fn every_variant_carries_its_headers_to_the_writer() {
        let server = headers_server()?;
        let flat: String = server.split_whitespace().collect();

        // The variants
        assert!(
            flat.contains("Accepted{headers:Box<CreateAnalysisAcceptedHeaders>,body:Box<"),
            "{server}"
        );
        assert!(
            flat.contains("NoContent{headers:Box<CreateAnalysisNoContentHeaders>}"),
            "{server}"
        );
        assert!(
            flat.contains(
                "Status4xx{status:::std::primitive::u16,headers:::axum::http::HeaderMap}"
            ),
            "{server}"
        );
        assert!(
            flat.contains(
                "Default{status:::std::primitive::u16,headers:::axum::http::HeaderMap,body:"
            ),
            "{server}"
        );

        // The writers
        assert!(
            flat.contains(
                r#"Self::Accepted{headers,body}=>{support::respond_json(202u16,"application/json",&body,headers.into_response_headers(),)"#
            ),
            "{server}"
        );
        assert!(
            flat.contains(
                "Self::NoContent{headers}=>{support::respond_empty(204u16,headers.into_response_headers())"
            ),
            "{server}"
        );
        assert!(
            flat.contains("support::respond_empty(status,support::ResponseHeaders::new(headers))"),
            "{server}"
        );
    }

    /// The named items one generated module defines at its top level, repeats included, with
    /// the names its `use` items bring in.
    fn top_level_names(source: &str) -> eyre::Result<Vec<String>> {
        let file = syn::parse_file(source)?;
        let mut names = Vec::new();
        for item in &file.items {
            match item {
                syn::Item::Struct(it) => names.push(it.ident.to_string()),
                syn::Item::Enum(it) => names.push(it.ident.to_string()),
                syn::Item::Trait(it) => names.push(it.ident.to_string()),
                syn::Item::Type(it) => names.push(it.ident.to_string()),
                syn::Item::Fn(it) => names.push(it.sig.ident.to_string()),
                syn::Item::Use(it) => use_names(&it.tree, &mut names),
                _ => {}
            }
        }
        Ok(names)
    }

    /// The names a `use` tree brings into scope.
    fn use_names(tree: &syn::UseTree, names: &mut Vec<String>) {
        match tree {
            syn::UseTree::Path(path) => use_names(&path.tree, names),
            syn::UseTree::Name(name) => names.push(name.ident.to_string()),
            syn::UseTree::Rename(rename) => names.push(rename.rename.to_string()),
            syn::UseTree::Group(group) => {
                for tree in &group.items {
                    use_names(tree, names);
                }
            }
            syn::UseTree::Glob(_) => {}
        }
    }

    /// A description whose arm types would meet other operations' types renders a client and a
    /// server that each define every name once, which is what rustc requires of a module.
    ///
    /// `foo`'s `400` payload would be `fooBad`'s request builder, and its `500` payload the enum
    /// of `fooInternalServer`'s two failures; each takes a suffix, with its header group beside it.
    #[test_util::test]
    fn arm_types_never_take_a_name_another_type_of_the_module_has() {
        let typed = json!({"X-Reason": {"schema": {"type": "string"}}});
        let generated = files(
            json!({
                "openapi": "3.1.0",
                "paths": {
                    "/a": {"get": {"operationId": "foo", "responses": {
                        "204": {"description": "done"},
                        "400": {"description": "refused", "headers": typed},
                        "500": {"description": "failed", "headers": typed},
                    }}},
                    "/b": {"get": {"operationId": "fooBad", "responses": {
                        "204": {"description": "done"},
                    }}},
                    "/c": {"get": {"operationId": "fooInternalServer", "responses": {
                        "204": {"description": "done"},
                        "409": {"description": "conflict"},
                        "500": {"description": "failed"},
                    }}},
                },
            }),
            &Config::default(),
        )?;
        for module in ["src/client.rs", "src/server.rs"] {
            let source = generated
                .get(camino::Utf8Path::new(module))
                .ok_or_eyre(format!("the crate has `{module}`"))?;
            let names = top_level_names(source)?;
            let mut seen = std::collections::BTreeSet::new();
            let repeated: Vec<&String> = names.iter().filter(|name| !seen.insert(*name)).collect();
            assert!(repeated.is_empty(), "`{module}` repeats {repeated:?}");
        }
        let client = &generated[camino::Utf8Path::new("src/client.rs")];
        let flat: String = client.split_whitespace().collect();
        // The other operations keep their names; the payloads and groups are the ones numbered.
        for name in [
            "pubstructFooBadRequest<'a>",
            "pubenumFooInternalServerError{",
            "pubstructFooBadRequest2{",
            "pubstructFooBadRequest2Headers{",
            "pubstructFooInternalServerError2{",
            "pubstructFooInternalServerError2Headers{",
        ] {
            assert!(
                flat.contains(name),
                "{}",
                indoc::formatdoc! {"
                    the client defines `{name}`:
                    {client}"}
            );
        }
        let server: String = generated[camino::Utf8Path::new("src/server.rs")]
            .split_whitespace()
            .collect();
        assert!(
            server.contains("pubstructFooBadRequest2Headers{"),
            "{server}"
        );
        assert!(
            server.contains("BadRequest{headers:Box<FooBadRequest2Headers>}"),
            "{server}"
        );
    }

    /// The generated server, whitespace removed, and the response enums it implements
    /// `ErrorResponse` for, each with the body type it names.
    fn error_constructors(document: Value) -> eyre::Result<(String, Vec<String>)> {
        let generated = files(document, &Config::default())?;
        let server: String = generated
            .get(camino::Utf8Path::new("src/server.rs"))
            .ok_or_eyre("a server")?
            .split_whitespace()
            .collect();
        let implemented = server
            .split("implsupport::ErrorResponse<")
            .skip(1)
            .filter_map(|rest| {
                let (body, rest) = rest.split_once(">for")?;
                let (name, _) = rest.split_once('{')?;
                Some(format!("{name}<{body}>"))
            })
            .collect();
        Ok((server, implemented))
    }

    /// No constructor where an error arm carries another body, or none, or where nothing takes a
    /// status no arm declares; one where every error arm's body is the same Rust type.
    #[test_util::test]
    fn only_operations_whose_error_arms_share_a_body_get_a_constructor() {
        let problem = json!({"description": "failed", "content": {"application/json": {
            "schema": {"$ref": "#/components/schemas/Problem"}}}});
        let text = json!({"description": "failed", "content": {"application/json": {
            "schema": {"type": "string"}}}});
        let plain = json!({"description": "failed", "content": {"text/plain": {
            "schema": {"type": "string"}}}});
        let identified = json!({"description": "failed", "content": {"application/json": {
            "schema": {"type": "string", "format": "uuid"}}}});
        let ok = json!({"description": "ok", "content": {"application/json": {
            "schema": {"type": "boolean"}}}});
        let (server, implemented) = error_constructors(json!({
            "openapi": "3.1.0",
            "paths": {
                "/mixed": {"get": {"operationId": "mixed", "responses": {
                    "404": problem, "409": text, "default": problem}}},
                "/empty": {"get": {"operationId": "empty", "responses": {
                    "401": {"description": "who"}, "default": problem}}},
                "/undefaulted": {"get": {"operationId": "undefaulted", "responses": {
                    "404": problem, "409": problem}}},
                "/defaulted": {"get": {"operationId": "defaulted", "responses": {
                    "200": ok, "default": problem}}},
                "/textual": {"get": {"operationId": "textual", "responses": {
                    "200": ok, "404": text, "default": plain}}},
                "/identified": {"get": {"operationId": "identified", "responses": {
                    "404": identified, "default": plain}}},
                "/shadowed": {"get": {"operationId": "shadowed", "responses": {
                    "0404": problem, "404": {"description": "gone"}, "default": problem}}},
            },
            "components": {"schemas": {"Problem": {"type": "object", "properties": {
                "title": {"type": "string"}}}}},
        }))?;
        // A JSON string, a format the configuration keeps as text, and a text body are all a
        // `String`; the second `404`, which a client never decodes by, does not count.
        assert_eq!(
            implemented,
            [
                "DefaultedResponse<super::types::read::Problem>",
                "IdentifiedResponse<::std::string::String>",
                "ShadowedResponse<super::types::read::Problem>",
                "TextualResponse<::std::string::String>",
            ],
            "{server}"
        );
        // A constructor with `default` alone builds it without a `match`.
        assert!(
            server.contains("letbody=::std::boxed::Box::new(body);Self::Default{status,headers:raw_headers,body,}}"),
            "{server}"
        );
    }

    /// An operation declaring no responses answers `204` with whatever headers its handler
    /// writes.
    #[test_util::test]
    fn the_synthesized_no_content_carries_headers() {
        let generated = files(
            json!({
                "openapi": "3.1.0",
                "paths": {"/ping": {"get": {"operationId": "ping"}}},
            }),
            &Config::default(),
        )?;
        let server = generated
            .get(camino::Utf8Path::new("src/server.rs"))
            .ok_or_eyre("a server")?;
        let flat: String = server.split_whitespace().collect();
        assert!(
            flat.contains("NoContent{headers:::axum::http::HeaderMap}"),
            "{server}"
        );
        assert!(
            flat.contains(
                "Self::NoContent{headers}=>{support::respond_empty(204u16,support::ResponseHeaders::new(headers))"
            ),
            "{server}"
        );
    }

    /// A `default` answered with a status another arm claims is refused `500`, because the client
    /// would decode it as that arm's body.
    ///
    /// Both kinds of claim: an exact code (`202`), and a code inside a range arm's class (`404`
    /// against `4XX`).
    /// An exact code inside a claimed class is spelled once, through the class, and adjacent
    /// claims merge, so the generated pattern has no alternative another covers or continues.
    #[test_util::test]
    fn a_default_answered_with_a_claimed_status_is_refused() {
        let problem = json!({"application/problem+json": {"schema": {"type": "object"}}});
        let generated = files(
            json!({
                "openapi": "3.1.0",
                "paths": {"/analyses": {"post": {
                    "operationId": "createAnalysis",
                    "responses": {
                        "202": {"description": "accepted", "content": {
                            "application/json": {"schema": {"type": "object"}},
                        }},
                        "404": {"description": "missing", "content": problem.clone()},
                        "4XX": {"description": "client error", "content": problem.clone()},
                        "5XX": {"description": "server error", "content": problem.clone()},
                        "default": {"description": "anything else", "content": problem},
                    },
                }}},
            }),
            &Config::default(),
        )?;
        let server = generated
            .get(camino::Utf8Path::new("src/server.rs"))
            .ok_or_eyre("a server")?;
        let flat: String = server.split_whitespace().collect();
        assert!(
            flat.contains(
                "Self::Default{status,headers,body}=>{if::std::matches!(status,202u16|400u16..=599u16){"
            ),
            "{server}"
        );
        assert!(
            flat.contains(r#"INTERNAL_SERVER_ERROR,::std::format!("thehandleranswered`default`"#),
            "{server}"
        );

        // A `default` beside no other arm claims every status, and is sent unchecked.
        let alone = files(
            json!({
                "openapi": "3.1.0",
                "paths": {"/analyses": {"post": {
                    "operationId": "createAnalysis",
                    "responses": {"default": {"description": "anything"}},
                }}},
            }),
            &Config::default(),
        )?;
        let alone = alone
            .get(camino::Utf8Path::new("src/server.rs"))
            .ok_or_eyre("a server")?;
        assert!(!alone.contains("matches!"), "{alone}");
    }

    /// A parameter declared with a JSON `content` travels as one value, the document's text, and
    /// the server reads that text back as JSON.
    #[test_util::test]
    fn a_content_parameter_travels_as_its_json_text() {
        let generated = files(
            json!({
                "openapi": "3.1.0",
                "paths": {"/items": {"get": {
                    "operationId": "list",
                    "parameters": [{
                        "name": "filter", "in": "query", "required": true,
                        "content": {"application/json": {"schema": {
                            "type": "object", "required": ["x"],
                            "properties": {"x": {"type": "string"}},
                        }}},
                    }],
                    "responses": {"200": {"description": "ok"}},
                }}},
            }),
            &Config::default(),
        )?;
        let read = |path: &str| {
            generated
                .get(camino::Utf8Path::new(path))
                .map(|text| text.split_whitespace().collect::<String>())
                .ok_or_eyre("a generated file")
        };
        let client = read("src/client.rs")?;
        assert!(
            client.contains("::serde_json::Value::String(::serde_json::to_string(value)"),
            "{client}"
        );
        let server = read("src/server.rs")?;
        assert!(server.contains("::serde_json::from_str(&text)"), "{server}");
        assert!(!server.contains("object:true"), "{server}");
    }

    /// One operation with one request body of the given media type and schema.
    fn body_client(media_type: &str, entry: &Value) -> eyre::Result<String> {
        client(json!({
            "openapi": "3.1.0",
            "paths": {"/upload": {"post": {
                "operationId": "upload",
                "requestBody": {"required": true, "content": {media_type: entry}},
                "responses": {"200": {"description": "ok"}},
            }}},
        }))
    }

    #[test_util::test]
    fn a_form_body_is_encoded_by_the_style_table_rather_than_as_json() {
        let rendered = body_client(
            "application/x-www-form-urlencoded",
            &json!({"schema": {"type": "object", "properties": {"grant_type": {"type": "string"}}}}),
        )?;
        assert!(
            rendered.contains("application/x-www-form-urlencoded"),
            "{rendered}"
        );
        assert!(
            rendered.contains("support::style::form_body("),
            "{rendered}"
        );
        // The body is still the typed struct: a form body differs from a JSON one in how it is
        // written, not in what the caller builds.
        assert!(!rendered.contains("request.json(body)"), "{rendered}");
    }

    #[test_util::test]
    fn a_form_bodys_encoding_reaches_the_generated_table() {
        let rendered = body_client(
            "application/x-www-form-urlencoded",
            &json!({
                "schema": {"type": "object", "properties": {"tag": {"type": "array", "items": {"type": "string"}}}},
                "encoding": {"tag": {"style": "spaceDelimited", "explode": false}},
            }),
        )?;
        assert!(
            rendered.contains("support::style::FormSpec"),
            "the encoding declaration did not reach the emitted table: {rendered}"
        );
        assert!(
            rendered.contains("support::style::Style::SpaceDelimited"),
            "{rendered}"
        );
        assert!(rendered.contains("explode: false"), "{rendered}");
    }

    #[test_util::test]
    fn a_multipart_bodys_parts_come_from_the_contract() {
        let rendered = body_client(
            "multipart/form-data",
            &json!({"schema": {"type": "object", "properties": {
                "file": {"type": "string", "format": "binary"},
                "name": {"type": "string"},
                "tags": {"type": "array", "items": {"type": "string"}},
            }}}),
        )?;
        assert!(rendered.contains("support::multipart::body("), "{rendered}");
        // One row per member, each classified from the type the member was actually given.
        assert!(
            rendered.contains(r#"name: "file""#) && rendered.contains("PartKind::File"),
            "{rendered}"
        );
        assert!(
            rendered.contains(r#"name: "name""#) && rendered.contains("PartKind::Text"),
            "{rendered}"
        );
        // An array is the item's kind, repeated — 3.1's rule. 3.0 would have said one JSON array
        // here, which is not what a server parsing repeated fields is looking for.
        assert!(
            rendered.contains(r#"name: "tags""#) && rendered.contains("repeated: true"),
            "{rendered}"
        );
        assert_eq!(rendered.matches("PartKind::Text").count(), 2, "{rendered}");
        // The boundary is chosen from the content, so the header cannot be set before the body
        // exists — which is why both come back from one call.
        assert!(rendered.contains("let (content_type, bytes)"), "{rendered}");
    }

    #[test_util::test]
    fn a_multipart_encoding_names_a_parts_content_type() {
        let rendered = body_client(
            "multipart/form-data",
            &json!({
                "schema": {"type": "object", "properties": {"metadata": {"type": "object"}}},
                "encoding": {"metadata": {"contentType": "application/json"}},
            }),
        )?;
        let flat: String = rendered.split_whitespace().collect();
        assert!(
            flat.contains(r#"content_type:::std::option::Option::Some("application/json""#),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_content_type_listing_several_alternatives_is_not_an_instruction() {
        // `cloudflare` writes ten comma-separated types on one part. That is the set a server
        // accepts, not a decision about what to send, and sending the whole string as one header
        // would be sending a content type that is not one.
        let rendered = body_client(
            "multipart/form-data",
            &json!({
                "schema": {"type": "object", "properties": {"module": {"type": "string", "format": "binary"}}},
                "encoding": {"module": {"contentType": "text/javascript, application/wasm, text/plain"}},
            }),
        )?;
        assert!(!rendered.contains("application/wasm"), "{rendered}");
        let flat: String = rendered.split_whitespace().collect();
        assert!(
            flat.contains("content_type:::std::option::Option::None"),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_text_body_is_a_string_and_a_binary_one_is_bytes() {
        let text = body_client("text/plain", &json!({"schema": {"type": "string"}}))?;
        assert!(text.contains("::std::string::String"), "{text}");
        assert!(text.contains(r#""text/plain""#), "{text}");

        let binary = body_client(
            "application/octet-stream",
            &json!({"schema": {"type": "string", "format": "binary"}}),
        )?;
        assert!(binary.contains("::std::vec::Vec<u8>"), "{binary}");
    }

    #[test_util::test]
    fn a_body_that_declares_only_a_wildcard_sends_something_a_server_can_read() {
        // `preference` sorts a wildcard last, which decides nothing when it is the only entry.
        // `Content-Type: */*` is not a content type, and 9 corpus bodies declare exactly that.
        let binary = body_client(
            "image/*",
            &json!({"schema": {"type": "string", "format": "binary"}}),
        )?;
        assert!(!binary.contains(r#""image/*""#), "{binary}");
        assert!(binary.contains("application/octet-stream"), "{binary}");
        assert!(binary.contains("::std::vec::Vec<u8>"), "{binary}");

        // The generated server accepts every type the wildcard matches, not the one the client
        // happens to send.
        let generated = files(
            json!({
                "openapi": "3.1.0",
                "paths": {"/upload": {"post": {
                    "operationId": "upload",
                    "requestBody": {"required": true, "content": {"image/*": {
                        "schema": {"type": "string", "format": "binary"},
                    }}},
                    "responses": {"200": {"description": "ok"}},
                }}},
            }),
            &Config::default(),
        )?;
        let server = generated
            .get(camino::Utf8Path::new("src/server.rs"))
            .ok_or_eyre("a server")?;
        assert!(
            server.contains(r#"mismatched_media_type(&["image/*", "application/octet-stream"])"#),
            "{server}"
        );
    }

    /// An operation that declares its own server is sent there while the client points at the
    /// document's server, and wherever the client points otherwise.
    #[test_util::test]
    fn an_operation_with_its_own_server_is_sent_there() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "servers": [{"url": "https://api.example.test"}],
            "paths": {"/assets": {"post": {
                "operationId": "upload",
                "servers": [{"url": "https://uploads.example.test"}],
                "responses": {"200": {"description": "ok"}},
            }}},
        }))?;
        let flat: String = rendered.split_whitespace().collect();
        assert!(
            flat.contains(
                r#"self.client.base_url()=="https://api.example.test"{"https://uploads.example.test"}"#
            ),
            "{rendered}"
        );
    }

    #[test_util::test]
    fn a_wildcard_over_a_real_schema_keeps_the_type_the_document_gave() {
        // `telnyx` writes `*/*` over a `$ref` to an object. A wildcard permits every content type,
        // so choosing bytes there would throw away a type the document supplied for no reason —
        // JSON is the one content type the declared schema actually fits.
        let rendered = body_client(
            "*/*",
            &json!({"schema": {"type": "object", "properties": {"start": {"type": "string"}}}}),
        )?;
        assert!(rendered.contains("request.json(body)"), "{rendered}");
        assert!(!rendered.contains("Vec<u8>"), "{rendered}");
    }

    #[test_util::test]
    fn a_default_that_claims_success_is_still_a_failure_variant() {
        // `weather-gov` writes a `302` and a `default` and no `2XX`, so the `default` is both the
        // success arm and the catch-all failure. Two answers about that used to disagree: the error
        // type counted two failure arms and declared an enum, while `send` counted one and decoded
        // the body straight into it — asking an enum that derives only `Debug, Clone` to
        // deserialize. The client did not compile, and no document in the quick tier had the shape.
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/briefing": {"get": {
                "operationId": "getBriefing",
                "responses": {
                    "302": {"description": "found"},
                    "default": {"description": "problem", "content": {"application/json": {"schema": {"type": "string"}}}},
                },
            }}},
        }))?;
        assert!(rendered.contains("pub enum GetBriefingError"), "{rendered}");
        // Every failure path puts the body in a variant rather than handing the enum to serde.
        assert!(
            rendered.contains("GetBriefingError::Status302"),
            "{rendered}"
        );
        assert!(rendered.contains("GetBriefingError::Default"), "{rendered}");
    }

    #[test_util::test]
    fn a_deprecated_operation_does_not_warn_in_the_consumers_crate() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/artists": {"get": {
                "operationId": "getArtists",
                "deprecated": true,
                "parameters": [{"name": "limit", "in": "query", "schema": {"type": "integer"}}],
                "responses": {"200": {"description": "ok"}},
            }}},
        }))?;
        assert!(rendered.contains("#[deprecated]"), "{rendered}");
        // The request's `params` field names the deprecated params type, and the struct being
        // deprecated itself exempts nothing — the field carries its own expectation.
        assert!(
            rendered.contains(indoc::indoc! {"
                )]
                    params: GetArtistsParams,"}),
            "{rendered}"
        );
        // The request is deprecated, so its own `impl` block uses a deprecated type — a warning
        // about code the consumer did not write. An `impl` cannot be deprecated, so it says the
        // only thing that distinguishes "this is the deprecated thing" from "this uses one".
        assert!(
            rendered.contains(
                r#"reason = "the generated request deliberately exposes deprecated API""#
            ),
            "{rendered}"
        );

        // The accessor is the same problem one level up: it is `#[deprecated]` itself, and it both
        // returns the deprecated request and constructs one. Carrying the attribute exempts it from
        // nothing — rustc lints the signature and the body — so it needs the expectation too.
        assert!(
            rendered.contains(
                r#"reason = "the generated accessor deliberately returns a deprecated operation""#
            ),
            "{rendered}"
        );

        // And an operation the document does not deprecate carries neither.
        let plain = client(json!({
            "openapi": "3.1.0",
            "paths": {"/artists": {"get": {"operationId": "getArtists", "responses": {"200": {"description": "ok"}}}}},
        }))?;
        assert!(!plain.contains("deprecated"), "{plain}");
    }

    #[test_util::test]
    fn a_type_that_names_a_deprecated_type_does_not_warn_in_the_consumers_crate() {
        // `okta` deprecates the `MtlsTrustCredentialsRevocation` component and not the `revocation`
        // property that holds one. Both renderings are faithful — and rustc lints the use anyway,
        // so the generated crate warned on every build about code its consumer did not write.
        let rendered = types(
            with_schemas(json!({
                "Retired": {"type": "string", "enum": ["a", "b"], "deprecated": true},
                "Holder": {
                    "type": "object",
                    "properties": {"revocation": {"$ref": "#/components/schemas/Retired"}},
                },
            })),
            &Config::default(),
        )?;
        // The public type stays deprecated, while generated code names a transparent hidden alias.
        // A field-level expectation cannot reach the `Deserialize` derive expansion at the same
        // span, and an item-wide expectation would be too broad.
        assert!(
            rendered.contains(
                r#"reason = "generated internals need a non-deprecated path to this public contract""#
            ),
            "{rendered}"
        );
        assert!(
            rendered.contains("pub(crate) mod __progeny_deprecated"),
            "{rendered}"
        );
        assert!(rendered.contains("pub(crate) type Retired"), "{rendered}");
        // Whether an alias is used is the consumer's build to decide: one the client or the server
        // alone names is unused once that edge is compiled out. So the module allows `dead_code`
        // as an inner attribute and expects none.
        let flat = squeezed(&rendered);
        assert!(
            flat.contains("mod__progeny_deprecated{#![allow(dead_code,"),
            "{rendered}"
        );
        assert!(!flat.contains("expect(dead_code"), "{rendered}");
        assert!(
            rendered.contains("pub revocation: Option<__progeny_deprecated::Retired>"),
            "{rendered}"
        );

        // A holder of something the document did not deprecate carries nothing.
        let plain = types(
            with_schemas(json!({
                "Live": {"type": "string", "enum": ["a", "b"]},
                "Holder": {
                    "type": "object",
                    "properties": {"revocation": {"$ref": "#/components/schemas/Live"}},
                },
            })),
            &Config::default(),
        )?;
        assert!(!plain.contains("allow(deprecated)"), "{plain}");
    }

    #[test_util::test]
    fn an_unreferenced_deprecated_type_has_no_unused_internal_alias() {
        let rendered = types(
            with_schemas(json!({
                "Retired": {"deprecated": true},
            })),
            &Config::default(),
        )?;
        assert!(rendered.contains("pub type Retired"), "{rendered}");
        assert!(!rendered.contains("pub(crate) type Retired"), "{rendered}");
    }

    #[test_util::test]
    fn an_operation_whose_only_response_is_default_still_has_a_success_path() {
        // `default` means "anything not otherwise claimed". With no `2XX` beside it, a `200` is
        // exactly that — so treating the arm as a failure would report every successful call as
        // one, which is what the first implementation did.
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {"default": {
                    "description": "whatever happens",
                    "content": {"application/json": {"schema": {"type": "string"}}},
                }},
            }}},
        }))?;
        assert!(
            rendered.contains("ResponseValue<String>, Error<String>"),
            "{rendered}"
        );
        let (_, arm) = rendered
            .split_once("200..=299 => {")
            .ok_or_eyre("the default arm answers every 2xx")?;
        assert!(
            arm.trim_start().starts_with("::std::result::Result::Ok"),
            "{rendered}"
        );

        // With a declared success beside it, `default` goes back to being the failure it claims.
        let with_success = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {
                    "200": {"description": "ok"},
                    "default": {"description": "anything else", "content": {"application/json": {"schema": {"type": "string"}}}},
                },
            }}},
        }))?;
        assert!(!with_success.contains("200..=299 =>"), "{with_success}");
        assert!(
            with_success.contains("ResponseValue<()>, Error<String>"),
            "{with_success}"
        );
    }

    #[test_util::test]
    fn only_a_server_url_a_client_could_actually_use_becomes_a_default() {
        let with_server = |servers: Value| -> eyre::Result<String> {
            let mut document = json!({
                "openapi": "3.1.0",
                "paths": {"/pets": {"get": {"operationId": "listPets", "responses": {"200": {"description": "ok"}}}}},
            });
            document
                .as_object_mut()
                .ok_or_eyre("test fixture should be an object")?
                .insert("servers".to_owned(), servers);
            client(document)
        };

        let absolute = with_server(json!([{"url": "https://example.invalid/v1"}]))?;
        assert!(
            absolute.contains("impl ::std::default::Default"),
            "{absolute}"
        );
        assert!(
            absolute.contains("https://example.invalid/v1"),
            "{absolute}"
        );

        // A relative URL is what the description is served next to, and only the caller knows what
        // that was; a templated one has variables progeny does not substitute. Both are perfectly
        // good things for a document to say and neither is a default a client could send to.
        for servers in [
            json!([{"url": "/api/v3"}]),
            json!([{"url": "https://{region}.example.invalid"}]),
        ] {
            let rendered = with_server(servers)?;
            assert!(
                !rendered.contains("impl ::std::default::Default"),
                "{rendered}"
            );
        }
    }

    #[test_util::test]
    fn an_undeclared_status_is_handed_back_raw_rather_than_given_a_shape() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {"200": {"description": "ok"}},
            }}},
        }))?;
        assert!(
            rendered.contains("Error::UnexpectedStatus(::std::boxed::Box::new(response))"),
            "{rendered}"
        );

        // …unless the document declares a `default` arm, which is exactly what claims the rest.
        let with_default = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "responses": {
                    "200": {"description": "ok"},
                    "default": {"description": "anything else"},
                },
            }}},
        }))?;
        assert!(
            !with_default.contains("Error::UnexpectedStatus("),
            "{with_default}"
        );
    }

    #[test_util::test]
    fn a_query_parameter_carries_the_style_the_document_asked_for() {
        let rendered = client(json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"get": {
                "operationId": "listPets",
                "parameters": [
                    {"name": "tags", "in": "query", "style": "pipeDelimited", "explode": false,
                     "schema": {"type": "array", "items": {"type": "string"}}},
                    {"name": "x-trace", "in": "header", "schema": {"type": "string"}},
                ],
                "responses": {"200": {"description": "ok"}},
            }}},
        }))?;
        assert!(
            rendered.contains("support::style::Style::PipeDelimited"),
            "{rendered}"
        );
        assert!(
            rendered.contains("support::style::query_pairs("),
            "{rendered}"
        );
        assert!(rendered.contains(r#""tags""#), "{rendered}");
        assert!(
            rendered.contains(r#".header("x-trace", support::style::header_value"#),
            "{rendered}"
        );
    }

    /// The reflection lives in the types crate and both edges re-export it beside `types`, so
    /// `super::operations` resolves in the server module exactly as it does in the one-crate
    /// packaging.
    #[test_util::test]
    fn a_workspace_re_exports_the_reflection_beside_the_types() {
        let config = Config {
            packaging: Packaging::Workspace,
            ..Config::default()
        };
        let rendered = files(pets_document(), &config)?;
        for half in ["client", "server"] {
            let path = format!("api-{half}/src/lib.rs");
            let root = rendered
                .get(camino::Utf8Path::new(&path))
                .ok_or_eyre(path)?;
            assert!(root.contains("pub use api_types::operations;"), "{root}");
        }
        let types_root = rendered
            .get(camino::Utf8Path::new("api-types/src/lib.rs"))
            .ok_or_eyre("types root")?;
        assert!(types_root.contains("pub mod operations;"), "{types_root}");
        let operations = rendered
            .get(camino::Utf8Path::new("api-types/src/operations.rs"))
            .ok_or_eyre("the reflection lives in the types crate")?;
        assert!(operations.contains("pub enum Route"), "{operations}");
        let server = rendered
            .get(camino::Utf8Path::new("api-server/src/server.rs"))
            .ok_or_eyre("server module")?;
        assert!(
            server.contains("operations::Route::ListPets.path()"),
            "{server}"
        );
    }

    /// The reflection is emitted wherever there is something to call, in every packaging, and
    /// the router registers its templates through it rather than beside it.
    #[test_util::test]
    fn the_reflection_rides_beside_the_types_in_every_packaging() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/pets": {
                    "get": {"operationId": "listPets", "responses": {"200": {"description": "ok"}}},
                    "post": {"operationId": "createPets", "responses": {"201": {"description": "made"}}},
                },
            },
        });
        let as_crate = files(document.clone(), &Config::default())?;
        let lib = &as_crate[camino::Utf8Path::new("src/lib.rs")];
        // Ungated: the module has no dependency, so neither feature has anything to guard.
        assert!(
            lib.contains(indoc::indoc! {"
                pub mod types;
                pub mod operations;"}),
            "{lib}"
        );
        let operations = &as_crate[camino::Utf8Path::new("src/operations.rs")];
        syn::parse_file(operations)?;
        assert!(
            operations.contains(indoc::indoc! {"
                ListPets,
                    CreatePets,"}),
            "{operations}"
        );
        let server = &as_crate[camino::Utf8Path::new("src/server.rs")];
        // One registration for the template, spelled through the reflection, and one handler
        // per method merged into it; no template literal in the router at all.
        assert!(
            server.contains("const { operations::Route::ListPets.path() }"),
            "{server}"
        );
        assert!(!server.contains(r#""/pets""#), "{server}");
        assert!(
            server
                .contains("pub fn http_method(method: operations::Method) -> ::axum::http::Method"),
            "{server}"
        );
        // Both edges carry the bridge, one type under two names.
        let client = &as_crate[camino::Utf8Path::new("src/client.rs")];
        assert!(
            client.contains("pub fn http_method(method: operations::Method) -> ::reqwest::Method"),
            "{client}"
        );
        // The support runtime is edition 2024 source that may write `let` chains (1.88); every
        // manifest states the floor rather than leaving an older toolchain to find out mid-module.
        let manifest = &as_crate[camino::Utf8Path::new("Cargo.toml")];
        assert!(manifest.contains(r#"edition = "2024""#), "{manifest}");
        assert!(manifest.contains(r#"rust-version = "1.88""#), "{manifest}");

        let module = Config {
            packaging: Packaging::Module,
            ..Config::default()
        };
        let nested = &files(document.clone(), &module)?[camino::Utf8Path::new("progeny.rs")];
        assert!(nested.contains("pub mod operations {"), "{nested}");
        assert!(nested.contains("pub enum Operation {"), "{nested}");

        // Turning the edges off does not turn the reflection off: it is what a program that
        // brings its own HTTP stack keys on.
        let types_only = Config {
            emit: crate::config::Emit {
                types: true,
                client: false,
                server: false,
            },
            ..Config::default()
        };
        let rendered = files(document, &types_only)?;
        let names: Vec<&str> = rendered.keys().map(|path| path.as_str()).collect();
        assert_eq!(
            names,
            [
                "Cargo.toml",
                "src/lib.rs",
                "src/operations.rs",
                "src/types.rs"
            ]
        );
    }

    /// Every module that spells the description's types allows `type_complexity` as an inner
    /// attribute, in every packaging, and nothing expects it.
    #[test_util::test]
    fn every_module_spelling_schema_types_allows_type_complexity() {
        let pet = json!({"type": "object", "properties": {"name": {"type": "string"}}});
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/pets": {"post": {
                "operationId": "addPet",
                "requestBody": {"content": {"application/json": {"schema": pet.clone()}}},
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": pet,
                }}}},
            }}},
        });
        let allow = "#![allow(clippy::type_complexity,";
        for &packaging in Packaging::VARIANTS {
            let config = Config {
                packaging,
                ..Config::default()
            };
            let rendered = files(document.clone(), &config)?;
            let allows: usize = rendered
                .values()
                .map(|text| squeezed(text).matches(allow).count())
                .sum();
            // One each for the types, client and server modules.
            assert_eq!(allows, 3, "{packaging:?}: {:?}", rendered.keys());
            for (path, text) in &rendered {
                assert!(
                    !squeezed(text).contains("expect(clippy::type_complexity"),
                    "{path}"
                );
            }
        }
    }

    /// The stem guard, at the one place it used to panic: a digit-led `operationId` is a
    /// valid identifier throughout, and the same spelling in all three surfaces.
    #[test_util::test]
    fn a_digit_led_operation_id_renders_in_every_surface() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/2fa/verify": {
                    "post": {"operationId": "2fa_verify", "responses": {"204": {"description": "ok"}}},
                },
            },
        });
        let rendered = files(document, &Config::default())?;
        for (path, text) in &rendered {
            if path.extension() == Some("rs") {
                syn::parse_file(text)
                    .map_err(|error| eyre::eyre!("{path} does not parse: {error}"))?;
            }
        }
        let client = &rendered[camino::Utf8Path::new("src/client.rs")];
        assert!(
            client.contains("pub fn _2fa_verify(&self) -> _2faVerifyRequest<'_>"),
            "{client}"
        );
        let server = &rendered[camino::Utf8Path::new("src/server.rs")];
        assert!(server.contains("pub enum _2faVerifyResponse"), "{server}");
        assert!(
            server.contains("operations::Route::_2faVerify.path()"),
            "{server}"
        );
        let operations = &rendered[camino::Utf8Path::new("src/operations.rs")];
        assert!(
            operations.contains(r#"rust_name: "_2fa_verify""#),
            "{operations}"
        );
    }

    #[test_util::test]
    fn generation_is_deterministic() {
        let document = with_schemas(json!({
            "A": {"type": "object", "properties": {"b": {"$ref": "#/components/schemas/B"}}},
            "B": {"type": "object", "properties": {"a": {"$ref": "#/components/schemas/A"}}},
        }));
        let once = types(document.clone(), &Config::default())?;
        let twice = types(document, &Config::default())?;
        assert_eq!(once, twice);
    }

    /// A description that exercises the wire from every direction: a body of each kind, a
    /// response of each kind, and types whose read forms spell every decoder helper.
    fn wire_fixture() -> serde_json::Value {
        json!({
            "openapi": "3.1.0",
            "paths": {
                "/pets/{id}": {"get": {
                    "operationId": "getPet",
                    "parameters": [
                        {"name": "id", "in": "path", "required": true, "style": "matrix",
                         "schema": {"type": "string"}},
                        {"name": "tags", "in": "query", "style": "pipeDelimited", "explode": false,
                         "schema": {"type": "array", "items": {"type": "string"}}},
                        {"name": "x-trace", "in": "header", "schema": {"type": "string"}},
                        {"name": "session", "in": "cookie", "schema": {"type": "string"}},
                    ],
                    "responses": {"200": {"description": "ok", "content": {"application/json": {
                        "schema": {"$ref": "#/components/schemas/Pet"}}}},
                                  "404": {"description": "gone"}},
                }},
                "/pets": {"post": {
                    "operationId": "createPet",
                    "requestBody": {"content": {"application/json": {
                        "schema": {"$ref": "#/components/schemas/Pet"}}}},
                    "responses": {"201": {"description": "made", "content": {"application/json": {
                        "schema": {"$ref": "#/components/schemas/Pet"}}}}},
                }},
                "/form": {"post": {
                    "operationId": "sendForm",
                    "requestBody": {"content": {"application/x-www-form-urlencoded": {
                        "schema": {"type": "object", "properties": {"a": {"type": "string"}}},
                        "encoding": {"a": {"style": "form", "explode": false}}}}},
                    "responses": {"204": {"description": "done"}},
                }},
                "/upload": {"post": {
                    "operationId": "upload",
                    "requestBody": {"content": {"multipart/form-data": {
                        "schema": {"type": "object", "properties": {
                            "file": {"type": "string", "format": "binary"},
                            "note": {"type": "string"}}}}}},
                    "responses": {"204": {"description": "done"}},
                }},
                "/note": {"post": {
                    "operationId": "sendNote",
                    "requestBody": {"content": {"text/plain": {"schema": {"type": "string"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
                "/blob": {"post": {
                    "operationId": "sendBlob",
                    "requestBody": {"content": {"application/octet-stream": {
                        "schema": {"type": "string", "format": "binary"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
            },
            "components": {"schemas": {
                "Pet": {"type": "object", "required": ["name"],
                        "properties": {"name": {"type": "string"},
                                       "mood": {"$ref": "#/components/schemas/Mood"},
                                       "owner": {"$ref": "#/components/schemas/Owner"},
                                       "event": {"$ref": "#/components/schemas/Event"}}},
                // A string enum, an untagged union and a tagged one: each read form's decoder
                // spells its own support helpers.
                "Mood": {"type": "string", "enum": ["calm", "wild"]},
                "Owner": {"oneOf": [{"type": "string"}, {"type": "integer"}]},
                "Event": {
                    "oneOf": [
                        {"$ref": "#/components/schemas/Fed"},
                        {"$ref": "#/components/schemas/Walked"},
                    ],
                    "discriminator": {"propertyName": "kind",
                                      "mapping": {"fed": "#/components/schemas/Fed",
                                                  "walked": "#/components/schemas/Walked"}},
                },
                "Fed": {"type": "object", "required": ["kind"],
                        "properties": {"kind": {"type": "string"}, "grams": {"type": "integer"}}},
                "Walked": {"type": "object", "required": ["kind"],
                           "properties": {"kind": {"type": "string"}, "km": {"type": "number"}}},
            }},
        })
    }

    /// Every `support::…` path a renderer spells resolves to an item the shipped module holds.
    ///
    /// The renderers write these paths as *strings into somebody else's crate*: progeny compiles
    /// the support items, but nothing in progeny's own build calls them by the emitted spelling,
    /// so renaming `support::style::cookie_pair` would build green here and break every
    /// generated crate with a cookie parameter. This resolves each spelled path against the
    /// emitted support module's actual items — the check the compiler cannot do across the
    /// generation boundary.
    #[test_util::test]
    fn every_support_path_the_renderers_spell_exists() {
        use std::collections::BTreeSet;

        // One document exercising every wire feature: path styles, query styles, header and
        // cookie parameters, all five body kinds, and a server half.
        let document = wire_fixture();
        let rendered = files(document, &Config::default())?;

        // Every item the emitted support module defines, as `module::item` relative paths —
        // plus the root-level spellings its glob re-exports (`pub use wire::*;`) create.
        let support = syn::parse_file(&rendered[camino::Utf8Path::new("src/support.rs")])?;
        let mut defined: BTreeSet<String> = BTreeSet::new();
        let mut reexported: Vec<String> = Vec::new();
        support_items(&support.items, "", &mut defined, &mut reexported);
        for module in reexported {
            let inner: Vec<String> = defined
                .iter()
                .filter_map(|path| path.strip_prefix(&format!("{module}::")))
                .map(ToOwned::to_owned)
                .collect();
            defined.extend(inner);
        }

        // Every `support::…` (or `super::support::…`) path the other modules spell.
        let mut spelled: BTreeSet<Vec<String>> = BTreeSet::new();
        for name in ["src/client.rs", "src/server.rs", "src/types.rs"] {
            let Some(text) = rendered.get(camino::Utf8Path::new(name)) else {
                continue;
            };
            let file = syn::parse_file(text)?;
            let mut visitor = SupportPaths {
                out: BTreeSet::new(),
            };
            syn::visit::Visit::visit_file(&mut visitor, &file);
            spelled.extend(visitor.out);
        }
        assert!(
            spelled.len() >= 10,
            "the fixture should exercise the wire: {spelled:?}"
        );

        // A spelled path resolves when some prefix of it names a defined item — the tail past
        // that is an enum variant or an associated function, which belongs to the item.
        for path in &spelled {
            let resolves =
                (1..=path.len()).any(|length| defined.contains(&path[..length].join("::")));
            assert!(
                resolves,
                "the renderers spell `support::{}`, which the shipped module does not define",
                path.join("::")
            );
        }
    }

    /// Every named item of the emitted support module, recursively, with `pub use x::*;`
    /// re-export modules collected for the caller to flatten.
    fn support_items(
        items: &[syn::Item],
        prefix: &str,
        defined: &mut std::collections::BTreeSet<String>,
        globs: &mut Vec<String>,
    ) {
        for item in items {
            let name = match item {
                syn::Item::Fn(it) => Some(it.sig.ident.to_string()),
                syn::Item::Struct(it) => Some(it.ident.to_string()),
                syn::Item::Enum(it) => Some(it.ident.to_string()),
                syn::Item::Trait(it) => Some(it.ident.to_string()),
                syn::Item::Type(it) => Some(it.ident.to_string()),
                syn::Item::Const(it) => Some(it.ident.to_string()),
                syn::Item::Mod(it) => {
                    let module = it.ident.to_string();
                    let inner = format!("{prefix}{module}::");
                    if let Some((_, items)) = &it.content {
                        support_items(items, &inner, defined, globs);
                    }
                    Some(module)
                }
                syn::Item::Use(it) => {
                    // `pub use wire::*;` at the root: remember the module whose items become
                    // root-level names. `pub use degradations::{Site, …};` names them outright.
                    if prefix.is_empty()
                        && let syn::UseTree::Path(path) = &it.tree
                    {
                        match &*path.tree {
                            syn::UseTree::Glob(_) => globs.push(path.ident.to_string()),
                            syn::UseTree::Group(group) => {
                                for tree in &group.items {
                                    if let syn::UseTree::Name(name) = tree {
                                        defined.insert(name.ident.to_string());
                                    }
                                }
                            }
                            syn::UseTree::Name(name) => {
                                defined.insert(name.ident.to_string());
                            }
                            syn::UseTree::Path(_) | syn::UseTree::Rename(_) => {}
                        }
                    }
                    None
                }
                _ => None,
            };
            if let Some(name) = name {
                defined.insert(format!("{prefix}{name}"));
            }
        }
    }

    /// Collects every path rooted at `support` (or `super::support`), without the root.
    struct SupportPaths {
        out: std::collections::BTreeSet<Vec<String>>,
    }

    impl<'ast> syn::visit::Visit<'ast> for SupportPaths {
        fn visit_path(&mut self, node: &'ast syn::Path) {
            let segments: Vec<String> = node
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect();
            let rest = match segments.first().map(String::as_str) {
                Some("support") => &segments[1..],
                Some("super") if segments.get(1).map(String::as_str) == Some("support") => {
                    &segments[2..]
                }
                _ => {
                    syn::visit::visit_path(self, node);
                    return;
                }
            };
            if !rest.is_empty() {
                self.out.insert(rest.to_vec());
            }
            syn::visit::visit_path(self, node);
        }
    }

    /// The API layer's style table and the shipped one are one variant list, held by the
    /// compiler.
    ///
    /// `style_tokens` spells the shipped enum's variants as *strings* into generated source, so
    /// no compiler links the two enums there. These two matches are that link: a variant added
    /// to either enum fails this test's build, where the drift it prevents — a style silently
    /// encoded as `form` by the shipped table's fallback, or generated crates that name a
    /// variant the shipped enum lacks — fails nothing in progeny's own build.
    #[test_util::test]
    fn the_two_style_enums_are_one_variant_list() {
        use crate::api::Style as Declared;
        use crate::support::style::Style as Shipped;
        fn bridge(style: Declared) -> Shipped {
            match style {
                Declared::Form => Shipped::Form,
                Declared::Simple => Shipped::Simple,
                Declared::Label => Shipped::Label,
                Declared::Matrix => Shipped::Matrix,
                Declared::SpaceDelimited => Shipped::SpaceDelimited,
                Declared::PipeDelimited => Shipped::PipeDelimited,
                Declared::DeepObject => Shipped::DeepObject,
            }
        }
        fn back(style: Shipped) -> Declared {
            match style {
                Shipped::Form => Declared::Form,
                Shipped::Simple => Declared::Simple,
                Shipped::Label => Declared::Label,
                Shipped::Matrix => Declared::Matrix,
                Shipped::SpaceDelimited => Declared::SpaceDelimited,
                Shipped::PipeDelimited => Declared::PipeDelimited,
                Shipped::DeepObject => Declared::DeepObject,
            }
        }
        for &style in Declared::VARIANTS {
            assert_eq!(back(bridge(style)), style);
        }
    }

    /// The manifest declares every crate the rendered surface names, not only what the named
    /// types use.
    ///
    /// A binary response arm carries a streaming body however the configuration spells bytes,
    /// is written without being buffered, and makes its enum one that cannot be cloned; the
    /// server needs no `bytes` crate for it, while the client still buffers into `Bytes`.
    #[test_util::test]
    fn a_binary_response_streams_whatever_the_configuration_says() {
        let bytes = json!({"description": "bytes", "content": {"application/pdf": {
            "schema": {"type": "string", "format": "binary"}}}});
        let document = json!({
            "openapi": "3.1.0",
            "info": {"title": "files", "version": "1"},
            "paths": {
                "/files": {"get": {"operationId": "download", "responses": {
                    "200": bytes, "4XX": bytes, "default": bytes}}},
                "/ping": {"get": {"operationId": "ping", "responses": {
                    "200": {"description": "ok", "content": {"text/plain": {
                        "schema": {"type": "string"}}}}}}},
                "/report": {"get": {"operationId": "report", "responses": {
                    "200": {"description": "ok", "content": {"text/plain": {
                        "schema": {"type": "string"}}}},
                    "default": bytes}}},
            },
        });
        let config = Config {
            formats: crate::config::Formats {
                bytes: crate::config::BytesRepr::Bytes,
                ..crate::config::Formats::default()
            },
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let server = &rendered[camino::Utf8Path::new("src/server.rs")];
        let flat: String = server.split_whitespace().collect();

        // Every binary arm, a range and `default` included, holds the stream, which the writer
        // takes whole.
        assert!(
            flat.contains("Ok{headers:::axum::http::HeaderMap,body:Box<::axum::body::Body>}"),
            "{server}"
        );
        assert!(flat.contains("Status4xx{status:::std::primitive::u16,headers:::axum::http::HeaderMap,body:Box<::axum::body::Body>,}"), "{server}");
        assert!(
            flat.contains(r#"support::respond_bytes(200u16,"application/pdf",*body,"#),
            "{server}"
        );
        assert!(!server.contains("::bytes::Bytes"), "{server}");
        // A stream is sent once, so only the enum without one is `Clone`.
        assert!(
            flat.contains("#[derive(Debug)]pubenumDownloadResponse{"),
            "{server}"
        );
        assert!(
            flat.contains("#[derive(Debug,Clone)]pubenumPingResponse{"),
            "{server}"
        );
        assert!(
            flat.contains("#[derive(Debug)]pubenumReportResponse{"),
            "{server}"
        );
        // A binary error body builds through the constructor as the stream it is.
        assert!(
            flat.contains("implsupport::ErrorResponse<::axum::body::Body>forDownloadResponse"),
            "{server}"
        );

        // The client still buffers into the configured `Bytes`; the server names no `bytes`.
        let client = &rendered[camino::Utf8Path::new("src/client.rs")];
        assert!(client.contains("::bytes::Bytes"), "{client}");
        let manifest = &rendered[camino::Utf8Path::new("Cargo.toml")];
        let server_feature = manifest
            .lines()
            .find(|line| line.starts_with("server = "))
            .ok_or_eyre("a server feature")?;
        assert!(!server_feature.contains("dep:bytes"), "{manifest}");
        let client_feature = manifest
            .lines()
            .find(|line| line.starts_with("client = "))
            .ok_or_eyre("a client feature")?;
        assert!(client_feature.contains("dep:bytes"), "{manifest}");
    }

    /// A `format: uuid` that appears only as a parameter gets no named contract on purpose — a
    /// `pub type` alias for one scalar would be noise — but the params struct still spells `uuid::Uuid`.
    /// Binary request and response bodies under `formats.bytes = "bytes"` spell `::bytes::Bytes`
    /// outside the type layer. A manifest computed from the named contracts alone shipped these
    /// API-surface types as crates that do not compile.
    #[test_util::test]
    fn the_manifest_declares_what_the_surface_names_beyond_the_types() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/pets/{id}": {"get": {
                    "operationId": "getPet",
                    "parameters": [{"name": "id", "in": "path", "required": true,
                        "schema": {"type": "string", "format": "uuid"}}],
                    "responses": {"200": {"description": "ok"}},
                }},
                "/upload": {"post": {
                    "operationId": "upload",
                    "requestBody": {"content": {"application/octet-stream": {
                        "schema": {"type": "string", "format": "binary"}}}},
                    "responses": {"204": {"description": "done"}},
                }},
                "/download": {"get": {
                    "operationId": "download",
                    "responses": {"200": {"description": "bytes", "content": {
                        "application/octet-stream": {
                            "schema": {
                                "type": "string",
                                "contentMediaType": "application/octet-stream"
                            }
                        }
                    }}},
                }},
            },
        });
        let config = Config {
            formats: crate::config::Formats {
                uuid: crate::config::UuidCrate::Uuid,
                bytes: crate::config::BytesRepr::Bytes,
                ..crate::config::Formats::default()
            },
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let manifest = &rendered[camino::Utf8Path::new("Cargo.toml")];
        assert!(manifest.contains(r#"uuid = { version = "1""#), "{manifest}");
        assert!(manifest.contains("dep:bytes"), "{manifest}");
        assert!(
            manifest.contains(r#"bytes = { version = "1""#),
            "{manifest}"
        );
        // The claim about where the crate is named, pinned so the manifest rule can follow it.
        let client = &rendered[camino::Utf8Path::new("src/client.rs")];
        assert!(client.contains("uuid::Uuid"), "{client}");
        assert!(client.contains("::bytes::Bytes"), "{client}");
        let server = &rendered[camino::Utf8Path::new("src/server.rs")];
        // A binary response streams whatever the configuration says.
        assert!(server.contains("Box<::axum::body::Body>"), "{server}");
        assert!(!server.contains("Box<::bytes::Bytes>"), "{server}");
        let flat: String = server.split_whitespace().collect();
        assert!(
            flat.contains(r#"respond_bytes(200u16,"application/octet-stream""#),
            "{server}"
        );
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(!types.contains("uuid::Uuid"), "{types}");
    }

    /// A wildcard and a stray member are no content type to send, so the server names a real one.
    #[test_util::test]
    fn the_server_writes_a_content_type_where_the_document_has_none() {
        let content = |media_type: &str| {
            json!({"description": "d", "content": {
                media_type: {"schema": {"type": "string", "format": "binary"}},
            }})
        };
        let document = json!({
            "openapi": "3.1.0",
            "info": {"title": "t", "version": "1"},
            "paths": {"/files": {"get": {"operationId": "getFile", "responses": {
                "200": content("image/png"),
                "201": content("image/*"),
                "202": content("*/*"),
                "203": content("text/*"),
                "400": content("string"),
            }}}},
        });
        let rendered = files(document, &Config::default())?;
        let server = &rendered[camino::Utf8Path::new("src/server.rs")];
        let flat: String = server.split_whitespace().collect();
        for reply in [
            r#"respond_bytes(200u16,"image/png""#,
            r#"respond_bytes(201u16,"application/octet-stream""#,
            r#"respond_bytes(202u16,"application/octet-stream""#,
            r#"respond_text(203u16,"text/plain""#,
            r#"respond_bytes(400u16,"application/octet-stream""#,
        ] {
            assert!(flat.contains(reply), "{reply}: {server}");
        }
    }

    /// Every crate of a workspace declares each format crate its source names, including a types
    /// crate whose lenient decoder reads a leaf only a typed header holds.
    ///
    /// A typed header's scalar gets no named contract, so nothing in the types it ships names
    /// `uuid::Uuid` or `jiff::Timestamp`. Its support module still implements the lenient
    /// decoder for both, because the client reads the header through the trait the types crate
    /// owns, and a manifest computed from the named types alone left the crate uncompilable.
    #[test_util::test]
    fn every_workspace_crate_declares_the_format_crates_its_source_names() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/jobs": {"post": {
                "operationId": "startJob",
                "responses": {"204": {"description": "started", "headers": {
                    "X-Request-Id": {"schema": {"type": "string", "format": "uuid"}},
                    "X-Started": {"schema": {"type": "string", "format": "date-time"}},
                }}},
            }}},
        });
        let config = Config {
            packaging: Packaging::Workspace,
            formats: crate::config::Formats {
                uuid: crate::config::UuidCrate::Uuid,
                date_time: crate::config::DateTimeCrate::Jiff,
                ..crate::config::Formats::default()
            },
            ..Config::default()
        };
        let rendered = files(document, &config)?;

        // The premise: the types crate implements the lenient decoder for both leaves.
        let types_support = rendered
            .get(camino::Utf8Path::new("api-types/src/support.rs"))
            .ok_or_eyre("the types crate ships a support module")?;
        assert!(types_support.contains("uuid::Uuid"), "{types_support}");
        assert!(types_support.contains("jiff::Timestamp"), "{types_support}");

        // Each crate's manifest declares every format crate one of its source files names.
        for krate in ["api-types", "api-client", "api-server"] {
            let manifest = rendered
                .get(camino::Utf8PathBuf::from(format!("{krate}/Cargo.toml")).as_path())
                .ok_or_eyre(format!("the workspace has `{krate}`"))?;
            let source: String = rendered
                .iter()
                .filter(|(path, _)| path.starts_with(krate) && path.extension() == Some("rs"))
                .map(|(_, text)| text.as_str())
                .collect();
            for dependency in ["uuid", "jiff", "chrono", "indexmap"] {
                if source.contains(&format!("{dependency}::")) {
                    assert!(
                        manifest.contains(&format!("\n{dependency} = ")),
                        "{}",
                        indoc::formatdoc! {"
                            `{krate}` names `{dependency}` and does not declare it:
                            {manifest}"}
                    );
                }
            }
        }
    }

    /// A lenient crate whose types hold a `HashMap` ships the decoder's impl for it, and one
    /// configured with the default map does not name `HashMap` at all.
    #[test_util::test]
    fn the_lenient_decoder_reads_a_hash_map_only_where_one_is_configured() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/tags": {"get": {
                "operationId": "getTags",
                "responses": {"200": {"description": "the tags", "content": {
                    "application/json": {"schema": {
                        "type": "object",
                        "properties": {"tags": {
                            "type": "object",
                            "additionalProperties": {"type": "string"},
                        }},
                    }},
                }}},
            }}},
        });
        let support = |map| -> eyre::Result<String> {
            let config = Config {
                map,
                ..Config::default()
            };
            let mut rendered = files(document.clone(), &config)?;
            rendered
                .remove(camino::Utf8Path::new("src/support.rs"))
                .ok_or_eyre("the crate ships a support module")
        };

        let hash_map = support(crate::config::MapKind::HashMap)?;
        assert!(
            hash_map.contains("Lenient<'de> for std::collections::HashMap<String, T>"),
            "{hash_map}"
        );
        // A consumer that refuses `HashMap` for its iteration order can build the default.
        let b_tree_map = support(crate::config::MapKind::BTreeMap)?;
        assert!(!b_tree_map.contains("HashMap"), "{b_tree_map}");
    }

    /// The `serde`, `serde_json`, `indoc` and `thiserror` lines a manifest declares, in order.
    fn baseline_dependencies(manifest: &str) -> Vec<&str> {
        manifest
            .lines()
            .filter(|line| {
                ["serde", "serde_json", "indoc", "thiserror"]
                    .iter()
                    .any(|krate| line.starts_with(&format!("{krate} = ")))
            })
            .collect()
    }

    /// A description with one parameterless operation answered by `204`.
    fn ping_document() -> Value {
        json!({
            "openapi": "3.1.0",
            "paths": {"/ping": {"post": {
                "operationId": "ping",
                "responses": {"204": {"description": "pong"}},
            }}},
        })
    }

    /// A types-only description with one tuple.
    fn pair_document() -> Value {
        with_schemas(json!({
            "Pair": {
                "type": "array",
                "prefixItems": [{"type": "string"}, {"type": "integer"}],
                "items": false,
            },
        }))
    }

    /// Each crate of a minimal workspace declares exactly the baseline crates its own source
    /// names, so Cargo's `unused_dependencies` lint has nothing to report in a consumer's build.
    #[test_util::test]
    fn a_minimal_workspace_declares_only_the_baseline_crates_each_crate_names() {
        let config = Config {
            packaging: Packaging::Workspace,
            ..Config::default()
        };
        let rendered = files(ping_document(), &config)?;
        let manifest = |krate: &str| {
            rendered
                .get(camino::Utf8PathBuf::from(format!("{krate}/Cargo.toml")).as_path())
                .ok_or_eyre(format!("the workspace has `{krate}`"))
        };

        // The types crate holds no type and no support module, so it names none of them.
        assert_eq!(
            baseline_dependencies(manifest("api-types")?),
            Vec::<&str>::new()
        );
        // The client reads no body and so formats no message with `indoc`.
        assert_eq!(
            baseline_dependencies(manifest("api-client")?),
            [
                r#"serde = { version = "1.0.164", features = ["derive"] }"#,
                r#"serde_json = "1""#,
                r#"thiserror = "2""#,
            ]
        );
        assert_eq!(
            baseline_dependencies(manifest("api-server")?),
            [
                r#"serde = { version = "1.0.164", features = ["derive"] }"#,
                r#"serde_json = "1""#,
                r#"indoc = "2""#,
                r#"thiserror = "2""#,
            ]
        );
    }

    /// A JSON Schema impl behind its feature that is the crate's only `serde_json` user makes
    /// `serde_json` optional, turned on by that feature beside `schemars`.
    #[test_util::test]
    fn a_crate_only_a_gated_schema_impl_names_is_optional_behind_its_gate() {
        let rendered = files(pair_document(), &json_schema_for(&["Pair"]))?;
        // The premise: the tuple's own serde names no `serde_json`, and there is no support module.
        assert!(!rendered.contains_key(camino::Utf8Path::new("src/support.rs")));
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(types.contains("::serde_json::Map"), "{types}");

        let manifest = &rendered[camino::Utf8Path::new("Cargo.toml")];
        assert!(
            manifest.contains(indoc::indoc! {r#"
                [features]
                schemars = ["dep:schemars", "dep:serde_json"]
            "#}),
            "{manifest}"
        );
        assert_eq!(
            baseline_dependencies(manifest),
            [
                r#"serde = { version = "1.0.164", features = ["derive"] }"#,
                r#"serde_json = { version = "1", optional = true }"#,
            ]
        );
    }

    /// The one-file module holds its modules inline, and names the crates that only a feature of
    /// the including crate uses as optional ones too, along with what progeny cannot name.
    #[test_util::test]
    fn the_module_lists_the_features_its_gates_name() {
        let config = Config {
            packaging: Packaging::Module,
            json_schema: Some(crate::config::JsonSchemaImpls {
                feature: Some("schema.v1".to_owned()),
                types: crate::config::TypeSelection::Only(vec!["Pair".to_owned()]),
            }),
            extra_derives: vec![crate::config::ExtraDerives {
                derives: vec!["::fixtures::Fixture".to_owned()],
                types: crate::config::TypeSelection::Only(vec!["Pair".to_owned()]),
                feature: Some("test-data".to_owned()),
                serde_attributes: crate::config::SerdeAttributes::Ignored,
                nested: true,
            }],
            ..Config::default()
        };
        let rendered = files(pair_document(), &config)?;
        let module = &rendered[camino::Utf8Path::new("progeny.rs")];
        assert!(
            module.starts_with(indoc::indoc! {r#"
                // Generated by progeny. Edits are overwritten on the next run.
                //
                // The crate that includes this file declares what it uses, beside the crates of its `extra-derives`:
                //
                // [features]
                // "schema.v1" = ["dep:schemars", "dep:serde_json"]
                // test-data = []
                //
                // [dependencies]
                // serde = { version = "1.0.164", features = ["derive"] }
                // serde_json = { version = "1", optional = true }
                // schemars = { version = "1", optional = true }
            "#}),
            "{module}"
        );
    }

    #[test_util::test]
    fn a_server_only_crate_under_the_bytes_knob_ships_a_manifest_cargo_accepts() {
        // The `server` feature names `dep:bytes` for a raw body or response, and the
        // dependency line lived inside the client-only block: a server-only crate shipped a
        // manifest cargo refuses, with generation reporting success. The raw *request* body is
        // the other half: the handler argument says `::bytes::Bytes`, so the extraction has to
        // convert what the reader hands back.
        let document = json!({
            "openapi": "3.1.0",
            "paths": {
                "/upload": {"post": {
                    "operationId": "upload",
                    "requestBody": {"content": {"application/octet-stream": {
                        "schema": {"type": "string", "contentMediaType": "application/octet-stream"},
                    }}},
                    "responses": {"204": {"description": "done"}},
                }},
            },
        });
        let config = Config {
            emit: crate::config::Emit {
                types: true,
                client: false,
                server: true,
            },
            formats: crate::config::Formats {
                bytes: crate::config::BytesRepr::Bytes,
                ..crate::config::Formats::default()
            },
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let manifest = &rendered[camino::Utf8Path::new("Cargo.toml")];
        assert!(manifest.contains("dep:bytes"), "{manifest}");
        assert!(
            manifest.contains(r#"bytes = { version = "1""#),
            "{manifest}"
        );
        let server = &rendered[camino::Utf8Path::new("src/server.rs")];
        assert!(
            server.contains("::bytes::Bytes::from(support::byte_body(body))"),
            "{server}"
        );
    }

    #[test_util::test]
    fn a_base64_property_stays_wire_text_under_the_bytes_representation_knob() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {},
            "components": {"schemas": {
                "Envelope": {
                    "type": "object",
                    "required": ["payload"],
                    "properties": {
                        "payload": {"type": "string", "contentEncoding": "base64"},
                    },
                },
            }},
        });
        let config = Config {
            formats: crate::config::Formats {
                bytes: crate::config::BytesRepr::Bytes,
                ..crate::config::Formats::default()
            },
            ..Config::default()
        };

        let rendered = files(document, &config)?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(types.contains("pub payload: String"), "{types}");
        assert!(!types.contains("pub payload: ::bytes::Bytes"), "{types}");
    }

    /// A `time` value is held in the shipped `Rfc3339`, whose serde impls are RFC 3339 text, and
    /// the support module carrying it ships even when nothing else would call for one.
    #[test_util::test]
    fn time_values_are_held_in_the_shipped_rfc3339_wrapper() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {},
            "components": {"schemas": {
                "Event": {
                    "type": "object",
                    "required": ["at"],
                    "properties": {
                        "at": {"type": "string", "format": "date-time"},
                        "days": {"type": "array", "items": {"type": "string", "format": "date"}},
                    },
                },
            }},
        });
        let config = Config {
            emit: crate::config::Emit {
                types: true,
                client: false,
                server: false,
            },
            serde_impl: crate::config::SerdeImpl::DeriveAlways,
            decoding: crate::config::Decoding::Strict,
            formats: crate::config::Formats {
                date_time: crate::config::DateTimeCrate::Time,
                ..crate::config::Formats::default()
            },
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(
            types.contains("pub at: super::support::Rfc3339<time::OffsetDateTime>"),
            "{types}"
        );
        assert!(
            types.contains("Vec<super::support::Rfc3339<time::Date>>"),
            "{types}"
        );
        let support = &rendered[camino::Utf8Path::new("src/support.rs")];
        assert!(support.contains("pub struct Rfc3339<T>"), "{support}");
        // `time`'s own serde impls are not the ones a payload goes through, so its `serde`
        // feature is not asked for; the wrapper formats and parses with these two.
        let manifest = &rendered[camino::Utf8Path::new("Cargo.toml")];
        assert!(
            manifest
                .contains(r#"time = { version = "0.3", features = ["formatting", "parsing"] }"#),
            "{manifest}"
        );
    }

    /// A workspace's client spells a `time` parameter with the types crate's wrapper, so a date a
    /// response carried is the same type a request takes.
    #[test_util::test]
    fn a_workspace_edge_reaches_the_types_crate_for_the_rfc3339_wrapper() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/events": {"get": {
                "operationId": "listEvents",
                "parameters": [{
                    "name": "since",
                    "in": "query",
                    "schema": {"type": "string", "format": "date"},
                }],
                "responses": {"204": {"description": "none"}},
            }}},
        });
        let config = Config {
            packaging: Packaging::Workspace,
            emit: crate::config::Emit {
                types: true,
                client: true,
                server: false,
            },
            formats: crate::config::Formats {
                date_time: crate::config::DateTimeCrate::Time,
                ..crate::config::Formats::default()
            },
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let client = &rendered[camino::Utf8Path::new("api-client/src/client.rs")];
        assert!(
            client.contains("::api_types::support::Rfc3339<time::Date>"),
            "{client}"
        );
        // The one definition is the types crate's, which has a support module for it alone.
        let types_root = &rendered[camino::Utf8Path::new("api-types/src/lib.rs")];
        assert!(types_root.contains("pub mod support;"), "{types_root}");
        let types_support = &rendered[camino::Utf8Path::new("api-types/src/support.rs")];
        assert!(
            types_support.contains("pub struct Rfc3339<T>"),
            "{types_support}"
        );
        let types_manifest = &rendered[camino::Utf8Path::new("api-types/Cargo.toml")];
        assert!(types_manifest.contains("time = "), "{types_manifest}");
        let client_support = &rendered[camino::Utf8Path::new("api-client/src/support.rs")];
        assert!(
            !client_support.contains("struct Rfc3339"),
            "{client_support}"
        );
    }

    #[test_util::test]
    fn ip_formats_use_the_dependency_free_standard_library_types() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {},
            "components": {"schemas": {
                "Address": {"type": "string", "format": "ip"},
                "V4Address": {"type": "string", "format": "ipv4"},
                "V6Address": {"type": "string", "format": "ipv6"},
            }},
        });

        let rendered = files(document, &Config::default())?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(types.contains("::std::net::IpAddr"), "{types}");
        assert!(types.contains("::std::net::Ipv4Addr"), "{types}");
        assert!(types.contains("::std::net::Ipv6Addr"), "{types}");
    }

    /// A description whose one type travels both ways, holds a shared enum, and answers a page.
    fn read_forms_document() -> Value {
        json!({
            "openapi": "3.1.0",
            "paths": {
                "/pets": {
                    "get": {
                        "operationId": "listPets",
                        "parameters": [
                            {"name": "cursor", "in": "query", "schema": {"type": "string"}},
                        ],
                        "responses": {"200": {"description": "ok", "content": {"application/json": {
                            "schema": {"$ref": "#/components/schemas/Page"},
                        }}}},
                    },
                    "post": {
                        "operationId": "createPet",
                        "requestBody": {"content": {"application/json": {
                            "schema": {"$ref": "#/components/schemas/Pet"},
                        }}},
                        "responses": {"201": {"description": "made", "content": {"application/json": {
                            "schema": {"$ref": "#/components/schemas/Pet"},
                        }}}},
                    },
                },
            },
            "components": {"schemas": {
                "Page": {"type": "object", "required": ["items"],
                         "properties": {"items": {"type": "array",
                                                  "items": {"$ref": "#/components/schemas/Pet"}},
                                        "next": {"type": "string"}}},
                "Pet": {"type": "object", "required": ["name"],
                        "properties": {"name": {"type": "string"},
                                       "mood": {"$ref": "#/components/schemas/Mood"}}},
                "Mood": {"type": "string", "enum": ["calm", "wild"]},
            }},
        })
    }

    /// The type layer splits by form: the strict `Pet` in the root, its read twin and the
    /// response-only `Page` in `read`, the shared `Mood` defined once and re-exported there, and
    /// the client and server spelling response positions through `read`.
    #[test_util::test]
    fn read_forms_live_in_a_read_module_beside_re_exported_shared_types() {
        let config = Config {
            emit: crate::config::Emit {
                types: true,
                client: true,
                server: true,
            },
            ..Config::default()
        };
        let rendered = files(read_forms_document(), &config)?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(types.contains("pub name: String,"), "{types}");
        assert!(types.contains("pub name: Option<String>,"), "{types}");
        assert!(types.contains("pub mod read {"), "{types}");
        assert!(types.contains("pub use super::Mood;"), "{types}");
        assert!(
            types.contains("impl ::std::convert::From<super::Pet> for Pet {"),
            "{types}"
        );
        assert!(types.contains("name: Some(value.name),"), "{types}");
        assert!(types.contains("pub struct Page {"), "{types}");
        assert!(types.contains("pub items: Option<Vec<Pet>>,"), "{types}");
        assert!(
            types.contains("pub extra: std::collections::BTreeMap<String, serde_json::Value>,"),
            "{types}"
        );
        // Every enum is open, in the one place it is defined.
        assert_eq!(types.matches("pub enum Mood {").count(), 1, "{types}");
        assert!(types.contains("Unknown(String),"), "{types}");
        // The read forms decode leniently and derive `Default`; the strict form does neither.
        assert!(
            types.contains("impl<'de> super::super::support::Lenient<'de> for Page {"),
            "{types}"
        );
        assert!(
            types.contains(indoc::indoc! {"
                #[derive(Clone, Debug, Default)]
                    pub struct Page {"}),
            "{types}"
        );
        assert!(
            !types.contains(indoc::indoc! {"
                #[derive(Clone, Debug, Default)]
                pub struct Pet {"}),
            "{types}"
        );
        assert!(types.contains("pub use super::support::{"), "{types}");
        assert!(types.contains("Degradations,"), "{types}");

        let client = &rendered[camino::Utf8Path::new("src/client.rs")];
        assert!(
            client.contains("ResponseValue<super::types::read::Page>"),
            "{client}"
        );
        assert!(
            client.contains("ResponseValue<super::types::read::Pet>"),
            "{client}"
        );
        // The body the request sends is the strict form, and it stays in the root.
        assert!(
            client.contains("pub body: ::std::option::Option<super::types::Pet>,"),
            "{client}"
        );
        assert!(client.contains("support::decode_lenient("), "{client}");
        assert!(client.contains("pub fn observe("), "{client}");
        assert!(client.contains("observed("), "{client}");
        assert!(!client.contains("support::decode_json("), "{client}");

        let server = &rendered[camino::Utf8Path::new("src/server.rs")];
        let flat: String = server.split_whitespace().collect();
        assert!(
            flat.contains("Ok{headers:::axum::http::HeaderMap,body:Box<super::types::read::Page>"),
            "{server}"
        );
        assert!(
            flat.contains(
                "Created{headers:::axum::http::HeaderMap,body:Box<super::types::read::Pet>"
            ),
            "{server}"
        );
        assert!(
            server.contains("::std::option::Option<super::types::Pet>"),
            "{server}"
        );

        let support = &rendered[camino::Utf8Path::new("src/support.rs")];
        assert!(support.contains("pub mod lenient {"), "{support}");
        assert!(support.contains("pub mod degradations {"), "{support}");
        assert!(support.contains("DegradedPage("), "{support}");
    }

    /// Strict decoding is the one-type world with an empty report: no read module, no lenient
    /// decoder, the client decoding through serde, and `ResponseValue` still carrying its
    /// (empty) degradations so a caller's code reads the same either way.
    #[test_util::test]
    fn strict_decoding_leaves_out_the_read_module_and_the_decoder() {
        let config = Config {
            decoding: crate::config::Decoding::Strict,
            emit: crate::config::Emit {
                types: true,
                client: true,
                server: true,
            },
            ..Config::default()
        };
        let rendered = files(read_forms_document(), &config)?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(!types.contains("pub mod read"), "{types}");
        assert!(!types.contains("Lenient"), "{types}");
        assert!(types.contains("Unknown(String),"), "still open: {types}");
        let client = &rendered[camino::Utf8Path::new("src/client.rs")];
        assert!(
            client.contains("ResponseValue<super::types::Page>"),
            "{client}"
        );
        assert!(client.contains("support::decode_json("), "{client}");
        assert!(!client.contains("decode_lenient"), "{client}");
        let support = &rendered[camino::Utf8Path::new("src/support.rs")];
        assert!(!support.contains("pub mod lenient"), "{support}");
        assert!(support.contains("pub mod degradations {"), "{support}");
        assert!(!support.contains("fn decode_lenient"), "{support}");
        assert!(support.contains("degradations: Degradations,"), "{support}");
    }

    /// A client that reads no JSON body but a typed header reads that header leniently, so it is
    /// rendered lenient: its workspace crate takes the report vocabulary from the types crate and
    /// ships the body decoder it never calls, rather than leaving it out of a runtime the header
    /// decoder shares.
    /// A server whose operations decode nothing still ships its request reader.
    #[test_util::test]
    fn a_client_that_reads_only_typed_headers_is_lenient() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/jobs": {"post": {
                "operationId": "startJob",
                "responses": {"204": {"description": "started", "headers": {
                    "X-Mode": {"schema": {"$ref": "#/components/schemas/Mode"}},
                }}},
            }}},
            "components": {"schemas": {"Mode": {"type": "string", "enum": ["fast", "slow"]}}},
        });
        let config = Config {
            packaging: Packaging::Workspace,
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let read = |path: &str| {
            rendered
                .get(camino::Utf8Path::new(path))
                .ok_or_eyre(format!("the workspace has `{path}`"))
        };

        // The type layer decodes the header's type leniently.
        let types = read("api-types/src/types.rs")?;
        assert!(types.contains("pub mod read {"), "{types}");
        assert!(read("api-types/src/support.rs")?.contains("pub mod lenient {"));

        // The client reads the header leniently, through the types crate's vocabulary, and
        // decodes no body leniently.
        let client_support = read("api-client/src/support.rs")?;
        assert!(
            client_support.contains(
                "pub use super::types::{Decoded, DegradationKind, Degradations, Lenient, Site};"
            ),
            "{client_support}"
        );
        let flat: String = client_support.split_whitespace().collect();
        assert!(
            flat.contains("pubasyncfndecode_lenient<"),
            "{client_support}"
        );
        assert!(flat.contains("pubfnlenient_header<"), "{client_support}");
        assert!(!flat.contains("fnstrict_header"), "{client_support}");
        let client = read("api-client/src/client.rs")?;
        assert!(client.contains("fn observed<T>("), "{client}");
        assert!(!client.contains("dead_code"), "{client}");
        assert!(
            client.contains("pub x_mode: ::std::option::Option<super::types::read::Mode>,"),
            "{client}"
        );

        // The server types the header and decodes no request.
        let server = read("api-server/src/server.rs")?;
        assert!(
            server.contains("pub x_mode: ::std::option::Option<super::types::read::Mode>,"),
            "{server}"
        );
        let server_support: String = read("api-server/src/support.rs")?
            .split_whitespace()
            .collect();
        assert!(
            server_support.contains("pubasyncfnreceive("),
            "{server_support}"
        );
    }

    /// A read form only a header left to the raw headers reaches still needs the lenient decoder,
    /// which its `Lenient` impl names, but a client with nothing typed to read has nothing to read
    /// leniently: it is rendered strict, and a workspace's client crate ships neither decoder nor
    /// observer call for nobody.
    #[test_util::test]
    fn a_read_form_only_an_untyped_header_reaches_leaves_the_client_strict() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/jobs": {"post": {
                "operationId": "startJob",
                "responses": {"204": {"description": "started", "headers": {
                    "X-Shape": {"schema": {"$ref": "#/components/schemas/Shape"}},
                }}},
            }}},
            "components": {"schemas": {"Shape": {
                "type": "object",
                "required": ["side"],
                "properties": {"side": {"type": "integer"}},
            }}},
        });
        let config = Config {
            packaging: Packaging::Workspace,
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let read = |path: &str| {
            rendered
                .get(camino::Utf8Path::new(path))
                .ok_or_eyre(format!("the workspace has `{path}`"))
        };

        // The type layer decodes the header's type leniently.
        let types = read("api-types/src/types.rs")?;
        assert!(types.contains("pub mod read {"), "{types}");

        // The client decodes nothing leniently, so it carries its own report and no decoder.
        let client_support = read("api-client/src/support.rs")?;
        assert!(
            !client_support.contains("fn decode_lenient"),
            "{client_support}"
        );
        assert!(
            client_support.contains("pub use degradations::{Decoded, Degradations};"),
            "{client_support}"
        );
        // Nothing it decodes is ever degraded, so it takes an observer without holding or calling
        // one, and has no code that only a degraded response would reach.
        let client = read("api-client/src/client.rs")?;
        let flat: String = client.split_whitespace().collect();
        assert!(flat.contains("pubfnobserve(self,_observe:"), "{client}");
        assert!(!client.contains("struct Observer"), "{client}");
        assert!(!client.contains("fn observed"), "{client}");
        assert!(!client.contains("dead_code"), "{client}");
        assert!(!client.contains("Headers"), "{client}");
    }

    /// The client module of one operation whose arms declare headers of every typed shape, with a
    /// JSON success, a header-only success and a `default` without headers, generated with the
    /// given decoding; and a paged listing whose page declares a header.
    fn headers_client(decoding: crate::config::Decoding) -> eyre::Result<String> {
        let config = Config {
            decoding,
            pagination: [(
                "list_pets".to_owned(),
                crate::config::Pagination {
                    cursor_param: "cursor".to_owned(),
                    next_cursor: "next".to_owned(),
                    items: "items".to_owned(),
                },
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let generated = files(
            json!({
                "openapi": "3.1.0",
                "paths": {
                    "/analyses": {"post": {
                        "operationId": "createAnalysis",
                        "responses": {
                            "202": {
                                "description": "accepted",
                                "headers": {
                                    "Location": {"required": true, "schema": {"type": "string"}},
                                    "Retry-After": {"schema": {"type": "integer"}},
                                    "X-Tags": {"schema": {"type": "array", "items": {"type": "string"}}},
                                    "X-Shape": {"content": {"application/json": {"schema": {
                                        "type": "object",
                                        "properties": {"side": {"type": "integer"}},
                                    }}}},
                                    "X-Old": {"deprecated": true, "schema": {"type": "string"}},
                                },
                                "content": {"application/json": {"schema": {
                                    "$ref": "#/components/schemas/Analysis",
                                }}},
                            },
                            "204": {
                                "description": "nothing",
                                "headers": {"X-Outcome": {"schema": {"type": "string"}}},
                            },
                            "default": {
                                "description": "else",
                                "content": {"application/json": {"schema": {"type": "object"}}},
                            },
                        },
                    }},
                    "/motd": {"get": {
                        "operationId": "getMotd",
                        "responses": {"200": {
                            "description": "text",
                            "headers": {"X-Edition": {"schema": {"type": "integer"}}},
                            "content": {"text/plain": {"schema": {"type": "string"}}},
                        }},
                    }},
                    "/pets": {"get": {
                        "operationId": "listPets",
                        "parameters": [
                            {"name": "cursor", "in": "query", "schema": {"type": "string"}},
                        ],
                        "responses": {"200": {
                            "description": "a page",
                            "headers": {"X-Total": {"schema": {"type": "integer"}}},
                            "content": {"application/json": {"schema": {
                                "$ref": "#/components/schemas/Page",
                            }}},
                        }},
                    }},
                },
                "components": {"schemas": {
                    "Analysis": {"type": "object", "required": ["id"],
                                 "properties": {"id": {"type": "string"}}},
                    "Page": {"type": "object", "required": ["items"],
                             "properties": {"items": {"type": "array", "items": {"type": "string"}},
                                            "next": {"type": "string"}}},
                }},
            }),
            &config,
        )?;
        let types = generated
            .get(camino::Utf8Path::new("src/types.rs"))
            .ok_or_eyre("the types")?;
        // The types a workspace's shared crate would ship name no HTTP crate: groups and payloads
        // are the client's.
        assert!(!types.contains("Headers"), "{types}");
        Ok(generated
            .get(camino::Utf8Path::new("src/client.rs"))
            .ok_or_eyre("a client")?
            .clone())
    }

    /// Read leniently, an arm that declares headers decodes to a payload of its body and a group
    /// of optional typed fields, read from rows that say how each spells its value, and the
    /// observer is shown the response once its headers' drift has joined its body's — for a
    /// header-only `204` as much as for a JSON body.
    /// An arm that declares none keeps its plain body.
    #[test_util::test]
    fn a_lenient_client_reads_typed_headers_into_the_arm_payload() {
        let client = headers_client(crate::config::Decoding::Lenient)?;
        let flat: String = client.split_whitespace().collect();

        // The group: every field optional, a deprecated header deprecated, typed fields only
        assert!(
            flat.contains("pubstructCreateAnalysisAcceptedHeaders{"),
            "{client}"
        );
        assert!(
            flat.contains("publocation:::std::option::Option<String>,"),
            "{client}"
        );
        assert!(
            flat.contains("pubretry_after:::std::option::Option<i64>,"),
            "{client}"
        );
        assert!(
            flat.contains("pubx_tags:::std::option::Option<Vec<String>>,"),
            "{client}"
        );
        assert!(flat.contains("#[deprecated]pubx_old:"), "{client}");
        assert!(!flat.contains("pubraw:"), "{client}");
        assert!(
            client.contains("a response without it reads as `None`"),
            "{client}"
        );

        // The reader: one row per header, recorded at the group's site
        assert!(
            flat.contains(
                "fnread(headers:&::reqwest::header::HeaderMap,report:&mutDegradations)->Self{"
            ),
            "{client}"
        );
        assert!(
            flat.contains(r#"location:support::lenient_header(headers,report,"CreateAnalysisAcceptedHeaders",&support::HeaderRow{name:"Location",origin:"/paths/~1analyses/post/responses/202/headers/Location",required:true,json:false,list:false,spelled:false,},),"#),
            "{client}"
        );
        assert!(
            flat.contains(r#"name:"Retry-After",origin:"/paths/~1analyses/post/responses/202/headers/Retry-After",required:false,json:false,list:false,spelled:true,"#),
            "{client}"
        );
        assert!(
            flat.contains(r#"name:"X-Tags",origin:"/paths/~1analyses/post/responses/202/headers/X-Tags",required:false,json:false,list:true,spelled:false,"#),
            "{client}"
        );
        assert!(
            flat.contains(r#"name:"X-Shape",origin:"/paths/~1analyses/post/responses/202/headers/X-Shape",required:false,json:true,list:false,spelled:false,"#),
            "{client}"
        );
        assert!(
            flat.contains("#[expect(deprecated,reason=") && flat.contains("fnread(headers:"),
            "{client}"
        );

        // The payloads, and the enum carrying them
        assert!(
            flat.contains(
                "pubstructCreateAnalysisAccepted{///Thebody.pubbody:super::types::read::Analysis,///Theheadersthe"
            ),
            "{client}"
        );
        assert!(
            flat.contains("pubstructCreateAnalysisNoContent{///Theheaders"),
            "{client}"
        );
        assert!(
            flat.contains(
                "Accepted(Box<CreateAnalysisAccepted>),///nothingNoContent(Box<CreateAnalysisNoContent>),"
            ),
            "{client}"
        );

        // The decode: headers read into the body's report, then observed once
        assert!(
            flat.contains(
                "letheaders=decoded.read_headers(CreateAnalysisAcceptedHeaders::read);observed(self.client,operations::Operation::CreateAnalysis,decoded.map(|body|CreateAnalysisAccepted{body,headers"
            ),
            "{client}"
        );
        assert!(
            flat.contains(
                "letmutdecoded=support::decode_empty(response,reading).await?;letheaders=decoded.read_headers(CreateAnalysisNoContentHeaders::read);observed(self.client,operations::Operation::CreateAnalysis,decoded.map(|()|CreateAnalysisNoContent{headers}),)"
            ),
            "{client}"
        );
        assert!(
            flat.contains(".map(::std::boxed::Box::new).map(CreateAnalysisSuccess::NoContent)"),
            "{client}"
        );
        // A text body has nothing to tolerate, and its header still reaches the observer.
        assert!(
            flat.contains(
                "letmutdecoded=support::decode_text(response,reading).await?;letheaders=decoded.read_headers(GetMotdOkHeaders::read);observed(self.client,operations::Operation::GetMotd,"
            ),
            "{client}"
        );

        // The page is the payload's body
        assert!(flat.contains("ResponseValue<ListPetsOk>"), "{client}");
        assert!(flat.contains("letpage=page.into_value().body;"), "{client}");
    }

    /// Read strictly, a required header is a plain field and an optional one an `Option`, and a
    /// header that does not match its declaration fails the response through `?`, never the
    /// observer.
    #[test_util::test]
    fn a_strict_client_reads_typed_headers_or_fails_the_response() {
        let client = headers_client(crate::config::Decoding::Strict)?;
        let flat: String = client.split_whitespace().collect();

        // The group: what the description requires is there
        assert!(flat.contains("publocation:String,"), "{client}");
        assert!(
            flat.contains("pubretry_after:::std::option::Option<i64>,"),
            "{client}"
        );
        assert!(
            client.contains("The description requires it, so a response without it fails."),
            "{client}"
        );

        // The reader and the decode
        assert!(
            flat.contains(
                "fnread(status:::reqwest::StatusCode,headers:&::reqwest::header::HeaderMap,)->::std::result::Result<Self,::std::boxed::Box<HeaderDecodeError>>{"
            ),
            "{client}"
        );
        assert!(
            flat.contains(r#"location:support::strict_header(status,headers,&support::HeaderRow{name:"Location","#),
            "{client}"
        );
        assert!(
            flat.contains(
                "letdecoded=support::decode_json(response,reading).await?;letheaders=CreateAnalysisAcceptedHeaders::read(decoded.status(),decoded.headers(),)?;decoded.map(|body|CreateAnalysisAccepted{body,headers"
            ),
            "{client}"
        );
        assert!(!flat.contains("observed("), "{client}");
        assert!(!flat.contains("lenient_header"), "{client}");
        assert!(client.contains("[`Error::HeaderDecode`]"), "{client}");

        // The page is the payload's body here too
        assert!(flat.contains("letpage=page.into_value().body;"), "{client}");
    }

    /// A strict workspace client carries its own report in a private support module, so it
    /// re-exports only what its runtime names, and leaves out the constructor and the report
    /// method only the lenient decoder calls: anything more is a warning in the consumer's build.
    #[test_util::test]
    fn a_strict_workspace_client_ships_only_the_report_it_uses() {
        let config = Config {
            decoding: crate::config::Decoding::Strict,
            packaging: Packaging::Workspace,
            ..Config::default()
        };
        let rendered = files(read_forms_document(), &config)?;
        let support = rendered
            .get(camino::Utf8Path::new("api-client/src/support.rs"))
            .ok_or_eyre("the client crate has a support module")?;
        assert!(support.contains("pub mod degradations {"), "{support}");
        assert!(
            support.contains("pub use degradations::{Decoded, Degradations};"),
            "{support}"
        );
        assert!(!support.contains("fn decoded("), "{support}");
        assert!(!support.contains("fn merge_tolerated("), "{support}");
        assert!(support.contains("fn into_decoded("), "{support}");
    }

    /// A stream over read forms asks the page's report about every member on its two paths
    /// before walking them, and walks them as the `Option`s they are.
    #[test_util::test]
    fn a_lenient_stream_checks_the_report_along_its_path() {
        let config = Config {
            pagination: [(
                "list_pets".to_owned(),
                crate::config::Pagination {
                    cursor_param: "cursor".to_owned(),
                    next_cursor: "next".to_owned(),
                    items: "items".to_owned(),
                },
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let rendered = files(read_forms_document(), &config)?;
        let client = &rendered[camino::Utf8Path::new("src/client.rs")];
        assert!(client.contains(".touches("), "{client}");
        // Asked with the constants the holder's read form carries, reached through its path from
        // the client: the client restates no pointer of its own.
        assert!(client.contains("read::Page::SITE_ITEMS.site()"), "{client}");
        assert!(client.contains("read::Page::SITE_NEXT.site()"), "{client}");
        assert!(client.contains("Error::DegradedPage("), "{client}");
        assert!(client.contains("page.map(|_| ())"), "{client}");
        assert!(client.contains(".and_then(|step| step.items)"), "{client}");
        assert!(
            client.contains(".and_then(|step| ::std::clone::Clone::clone(&step.next))"),
            "{client}"
        );
        assert!(client.contains(".unwrap_or_default()"), "{client}");
    }

    /// Under strict decoding there is no report to ask, and an absent list is an empty page too.
    #[test_util::test]
    fn a_strict_stream_reads_the_page_as_it_is() {
        let mut document = read_forms_document();
        let config = Config {
            decoding: crate::config::Decoding::Strict,
            pagination: [(
                "list_pets".to_owned(),
                crate::config::Pagination {
                    cursor_param: "cursor".to_owned(),
                    next_cursor: "next".to_owned(),
                    items: "items".to_owned(),
                },
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let client = |document: &serde_json::Value| -> eyre::Result<String> {
            let rendered = files(document.clone(), &config)?;
            Ok(rendered[camino::Utf8Path::new("src/client.rs")].clone())
        };
        let required = client(&document)?;
        assert!(required.contains(".map(|step| step.items)"), "{required}");
        assert!(
            required.contains(".and_then(|step| ::std::clone::Clone::clone(&step.next))"),
            "{required}"
        );
        assert!(!required.contains("DegradedPage"), "{required}");

        document["components"]["schemas"]["Page"]["required"] = json!([]);
        let optional = client(&document)?;
        assert!(
            optional.contains(".and_then(|step| step.items)"),
            "{optional}"
        );
        assert!(optional.contains(".unwrap_or_default()"), "{optional}");
    }

    /// A twinned type reached through an alias and a boxed union payload converts through the
    /// alias's target and derefs the box before the method chain, or the conversion does not
    /// compile — which `posthog` showed.
    #[test_util::test]
    fn a_conversion_goes_through_aliases_and_derefs_boxes_first() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/things": {"post": {
                "operationId": "postThing",
                "requestBody": {"required": true, "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Thing"},
                }}},
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Thing"},
                }}}},
            }}},
            "components": {"schemas": {
                "Thing": {"type": "object", "required": ["name", "parts", "either"],
                          "properties": {"name": {"type": "string"},
                                         "parts": {"$ref": "#/components/schemas/Parts"},
                                         "either": {"$ref": "#/components/schemas/Either"}}},
                "Parts": {"type": "array", "items": {"$ref": "#/components/schemas/Part"}},
                "Part": {"type": "object", "required": ["id"],
                         "properties": {"id": {"type": "integer"}}},
                "Either": {"oneOf": [{"$ref": "#/components/schemas/Parts"},
                                     {"$ref": "#/components/schemas/Part"}]},
            }},
        });
        let rendered = files(document, &Config::default())?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(
            types.contains("impl ::std::convert::From<super::Thing> for Thing {"),
            "{types}"
        );
        // The alias `Parts` converts element by element rather than through an `Into` it lacks.
        assert!(
            types.contains(".map(::std::convert::Into::into)"),
            "{types}"
        );
        assert!(!types.contains("Into::into(value.parts)"), "{types}");
        // The boxed union payload is unboxed into a binding before the chain.
        assert!(types.contains("let unboxed = *value;"), "{types}");
        assert!(!types.contains("*value\n"), "{types}");
    }

    /// A twinned type inside a presence-preserving member converts through `Presence::map`,
    /// which the shipped support module defines beside `Option`'s, and a required member declared
    /// `type: null` is read as required, its `()` reading the `null` itself.
    #[test_util::test]
    fn a_presence_member_converts_and_a_null_member_allows_null() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/things": {"post": {
                "operationId": "postThing",
                "requestBody": {"required": true, "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Thing"},
                }}},
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Thing"},
                }}}},
            }}},
            "components": {"schemas": {
                "Thing": {"type": "object", "required": ["name", "nothing"],
                          "properties": {"name": {"type": "string"},
                                         "nothing": {"type": "null"},
                                         "part": {"type": ["object", "null"], "required": ["id"],
                                                  "properties": {"id": {"type": "integer"}}}}},
            }},
        });
        let config = Config {
            preserve_optional_nullable: true,
            ..Config::default()
        };
        let rendered = files(document, &config)?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        let support = &rendered[camino::Utf8Path::new("src/support.rs")];
        assert!(types.contains("part: value.part.map("), "{types}");
        assert!(
            support.contains("pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Presence<U>"),
            "{support}"
        );
        let nothing = types
            .find("Self::SITE_NOTHING")
            .ok_or_eyre("the null member's site")?;
        let after = &types[nothing..];
        let declared = after.find("Declared::").ok_or_eyre("its declaration")?;
        assert!(
            after[declared..].starts_with("Declared::Required"),
            "{after}"
        );
    }

    /// A required member typed by a `type: null` component, or by an alias of one, is read the
    /// way a member declared `type: null` in place is, because an alias is read as what it names:
    /// as required, its `()` reading the `null` itself.
    #[test_util::test]
    fn a_member_typed_by_an_alias_of_null_allows_null() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/things": {"post": {
                "operationId": "postThing",
                "requestBody": {"required": true, "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Thing"},
                }}},
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Thing"},
                }}}},
            }}},
            "components": {"schemas": {
                "Nil": {"type": "null"},
                "ViaNil": {"oneOf": [{"$ref": "#/components/schemas/Nil"}]},
                "Thing": {"type": "object", "required": ["name", "nil", "via"],
                          "properties": {"name": {"type": "string"},
                                         "nil": {"$ref": "#/components/schemas/Nil"},
                                         "via": {"$ref": "#/components/schemas/ViaNil"}}},
            }},
        });
        let rendered = files(document, &Config::default())?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        for site in ["Self::SITE_NIL", "Self::SITE_VIA"] {
            let at = types.find(site).ok_or_eyre("the member's site")?;
            let after = &types[at..];
            let declared = after.find("Declared::").ok_or_eyre("its declaration")?;
            assert!(
                after[declared..].starts_with("Declared::Required"),
                "{site}: {after}"
            );
        }
    }

    /// A deprecated type that twins converts through the non-deprecated aliases, so neither the
    /// conversion nor the decoder carries an expectation that nothing would fulfil — which the
    /// consumer's build denies as loudly as a real warning.
    #[test_util::test]
    fn a_deprecated_twin_carries_no_unfulfilled_expectation() {
        let document = json!({
            "openapi": "3.1.0",
            "paths": {"/things": {"post": {
                "operationId": "postThing",
                "requestBody": {"required": true, "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Thing"},
                }}},
                "responses": {"200": {"description": "ok", "content": {"application/json": {
                    "schema": {"$ref": "#/components/schemas/Thing"},
                }}}},
            }}},
            "components": {"schemas": {
                "Thing": {"type": "object", "deprecated": true, "required": ["name"],
                          "properties": {"name": {"type": "string"},
                                         "old": {"type": "string", "deprecated": true}}},
            }},
        });
        let rendered = files(document, &Config::default())?;
        let types = &rendered[camino::Utf8Path::new("src/types.rs")];
        assert!(
            types.contains("for __progeny_deprecated::Thing {"),
            "{types}"
        );
        // The one place the impl names a deprecated item is a member, and that statement carries
        // the expectation.
        let (_, conversion) = types
            .split_once("impl ::std::convert::From<super::__progeny_deprecated::Thing>")
            .ok_or_eyre("the conversion is rendered")?;
        let (before, _) = types
            .split_once("impl ::std::convert::From<super::__progeny_deprecated::Thing>")
            .ok_or_eyre("the conversion is rendered")?;
        assert!(
            !before.trim_end().ends_with(")]"),
            "no expectation on the impl: {types}"
        );
        assert!(
            conversion.contains("must fill this deprecated contract member"),
            "{conversion}"
        );
    }
}
