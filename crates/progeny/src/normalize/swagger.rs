//! Swagger 2.0 documents rewritten into the OpenAPI 3.0 document they describe.
//!
//! Swagger 2.0's schema dialect is the one OpenAPI 3.0 inherited, so once rewritten the document is
//! read as any document declaring 3.0, and 3.0's schema rewrites apply to it unchanged.
//! What the rewrite changes is where things live: `definitions` is `components.schemas`, a `body`
//! or `formData` parameter is the operation's `requestBody`, a response `schema` sits under
//! `content` once per media type `produces` lists, and a top-level parameter or response is copied
//! into each place that references it.
//!
//! Every position after this one is the converted document's, for diagnostics and configuration
//! alike.
//! A finding made here is reported where the converted document holds the decision, and names
//! the Swagger member it came from where that position does not make it plain.
//! A member the rewrite reads and finds the wrong shape stays where it was, among the members
//! nothing interprets, and the rewrite goes on as though it were absent.

use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::{METHODS, SUBSCHEMA, SUBSCHEMA_ARRAY, SUBSCHEMA_MAP, is_extension};
use crate::diag::{Action, BreakageClass, Ctx, Diagnostic, JsonPointer};
use crate::value::typed;

const URLENCODED: &str = "application/x-www-form-urlencoded";
const MULTIPART: &str = "multipart/form-data";

/// The members of a path, query or header parameter, and of a response header, that describe its
/// value, which OpenAPI 3 holds in the parameter's `schema`.
const SCHEMA_KEYWORDS: [&str; 17] = [
    "type",
    "format",
    "items",
    "enum",
    "default",
    "maximum",
    "minimum",
    "exclusiveMaximum",
    "exclusiveMinimum",
    "maxLength",
    "minLength",
    "pattern",
    "maxItems",
    "minItems",
    "uniqueItems",
    "multipleOf",
    "x-nullable",
];

/// Rewrite a Swagger 2.0 document into the OpenAPI 3.0 document it describes.
pub(super) fn upgrade(mut root: Map<String, Value>, ctx: &mut Ctx) -> Map<String, Value> {
    let at = JsonPointer::root();
    root.remove("swagger");
    let host = typed(&mut root, "host", ctx, "a string", string);
    let base_path = typed(&mut root, "basePath", ctx, "a string", string);
    let schemes = typed(&mut root, "schemes", ctx, "an array of strings", strings);
    let consumes = typed(&mut root, "consumes", ctx, "an array of strings", strings);
    let produces = typed(&mut root, "produces", ctx, "an array of strings", strings);
    let parameters = typed(&mut root, "parameters", ctx, "an object", object);
    let responses = typed(&mut root, "responses", ctx, "an object", object);
    let mut upgrade = Upgrade {
        ctx,
        consumes: consumes.unwrap_or_default(),
        produces: produces.unwrap_or_default(),
        parameters: parameters.unwrap_or_default(),
        responses: responses.unwrap_or_default(),
        host,
        base_path,
        schemes: schemes.unwrap_or_default(),
    };

    let servers = upgrade.servers(&upgrade.schemes);
    if upgrade.host.is_none() && !upgrade.schemes.is_empty() {
        upgrade.ctx.report(Diagnostic::new(
            BreakageClass::ServerScheme,
            Action::Degrade,
            at.child("servers"),
            "the document declares `schemes` but no `host`, and a server without a host is \
             relative to wherever the document is served, which keeps no scheme; requests use \
             the scheme of the client's base URL",
        ));
    }
    if let Some(Value::Object(paths)) = root.get_mut("paths") {
        upgrade.paths(paths);
    }
    let mut components = Map::new();
    if let Some(mut definitions) = typed(&mut root, "definitions", upgrade.ctx, "an object", object)
    {
        upgrade.definitions(&mut definitions);
        components.insert("schemas".to_owned(), Value::Object(definitions));
    }
    let security_schemes = upgrade.security_schemes(&mut root);
    if !security_schemes.is_empty() {
        components.insert(
            "securitySchemes".to_owned(),
            Value::Object(security_schemes),
        );
    }
    if !components.is_empty() {
        root.insert("components".to_owned(), Value::Object(components));
    }
    if !servers.is_empty() {
        root.insert("servers".to_owned(), Value::Array(servers));
    }
    root.insert("openapi".to_owned(), Value::String("3.0.3".to_owned()));
    root
}

/// The rewrite, and what the document says once for every operation.
struct Upgrade<'a> {
    ctx: &'a mut Ctx,
    /// The media types of an operation that declares none of its own.
    consumes: Vec<String>,
    produces: Vec<String>,
    /// The top-level parameters and responses, copied into each place that references one.
    parameters: Map<String, Value>,
    responses: Map<String, Value>,
    /// What every server URL is built from.
    host: Option<String>,
    base_path: Option<String>,
    schemes: Vec<String>,
}

/// A parameter an operation declares, and where the Swagger document wrote it.
#[derive(Clone)]
struct Declared {
    /// The position of the parameter, or of the reference to it.
    source: JsonPointer,
    /// The parameter, taken from the top-level `parameters` when the document references one
    /// there.
    parameter: Map<String, Value>,
}

impl Declared {
    /// Whether the two declare one parameter: OpenAPI knows a parameter by its name and location,
    /// and an operation's overrides its path item's with both the same.
    fn is_same(&self, other: &Self) -> bool {
        let (name, location) = (self.member("name"), self.member("in"));
        name.is_some()
            && location.is_some()
            && name == other.member("name")
            && location == other.member("in")
    }

    fn member(&self, key: &str) -> Option<&str> {
        self.parameter.get(key).and_then(Value::as_str)
    }

    fn location(&self) -> &str {
        self.member("in").unwrap_or_default()
    }

    /// The parameter as a finding names it: by where the Swagger document wrote it.
    fn describe(&self) -> String {
        let location = self.location();
        match self.member("name") {
            Some(name) => format!("the `{name}` {location} parameter of `{}`", self.source),
            None => format!("the {location} parameter of `{}`", self.source),
        }
    }
}

impl Upgrade<'_> {
    /// The servers the document's `host` and `basePath` give, one per scheme.
    fn servers(&self, schemes: &[String]) -> Vec<Value> {
        let base_path = self.base_path.as_deref().unwrap_or("/");
        let urls: Vec<String> = match &self.host {
            // OpenAPI 3's spelling of "whichever scheme the document is served over", which is
            // what Swagger 2.0 means by naming none.
            Some(host) if schemes.is_empty() => vec![format!("//{host}{base_path}")],
            Some(host) => schemes
                .iter()
                .map(|scheme| format!("{scheme}://{host}{base_path}"))
                .collect(),
            None => self.base_path.iter().cloned().collect(),
        };
        urls.into_iter().map(|url| json!({"url": url})).collect()
    }

    fn paths(&mut self, paths: &mut Map<String, Value>) {
        for (route, item) in paths.iter_mut() {
            if let Value::Object(item) = item
                && !is_extension(route)
            {
                let at = JsonPointer::root().child("paths").child(route.clone());
                self.path_item(item, &at);
            }
        }
    }

    /// A path item, whose parameters move into each of its operations.
    fn path_item(&mut self, item: &mut Map<String, Value>, at: &JsonPointer) {
        let inherited = self.parameter_list(item, at).unwrap_or_default();
        for method in METHODS {
            let Some(Value::Object(operation)) = item.get_mut(method) else {
                continue;
            };
            if !self.operation(operation, &inherited, &at.child(method)) {
                item.remove(method);
            }
        }
    }

    /// The parameters a path item or an operation lists, which leave it.
    ///
    /// Returns `None` for a list that is not an array of objects, which stays where it is for the
    /// parameter reader to report.
    fn parameter_list(
        &self,
        node: &mut Map<String, Value>,
        at: &JsonPointer,
    ) -> Option<Vec<Declared>> {
        let list = match node.remove("parameters") {
            Some(Value::Array(list)) if list.iter().all(Value::is_object) => list,
            Some(other) => {
                node.insert("parameters".to_owned(), other);
                return None;
            }
            None => return Some(Vec::new()),
        };
        let declared = list
            .into_iter()
            .enumerate()
            .filter_map(|(index, parameter)| match parameter {
                Value::Object(parameter) => Some(Declared {
                    source: at.child("parameters").child(index.to_string()),
                    parameter: inlined(parameter, "parameters", &self.parameters),
                }),
                // Unreachable: the guard above checked every element.
                _ => None,
            })
            .collect();
        Some(declared)
    }

    /// Rewrite one operation, saying whether it is kept: an operation whose request cannot be
    /// built is removed.
    fn operation(
        &mut self,
        operation: &mut Map<String, Value>,
        inherited: &[Declared],
        at: &JsonPointer,
    ) -> bool {
        let consumes = self
            .ctx
            .at(at, |ctx| {
                typed(operation, "consumes", ctx, "an array of strings", strings)
            })
            .unwrap_or_else(|| self.consumes.clone());
        let produces = self
            .ctx
            .at(at, |ctx| {
                typed(operation, "produces", ctx, "an array of strings", strings)
            })
            .unwrap_or_else(|| self.produces.clone());
        match self.parameter_list(operation, at) {
            Some(own) => {
                if !self.parameters(operation, inherited, own, &consumes, at) {
                    return false;
                }
            }
            // The list stays for the parameter reader to report, so there is nothing to merge the
            // path item's parameters into, and this operation goes without them.
            None if !inherited.is_empty() => self.ctx.report(Diagnostic::new(
                BreakageClass::MalformedMember,
                Action::Degrade,
                at.child("parameters"),
                "`parameters` should be an array of objects, so the path item's parameters \
                 cannot be merged into it; kept the member verbatim and ignored it for \
                 generation, and the operation goes without the path item's parameters",
            )),
            None => {}
        }

        if let Some(Value::Object(responses)) = operation.get_mut("responses") {
            for (status, response) in responses.iter_mut() {
                if !is_extension(status) {
                    let at = at.child("responses").child(status.clone());
                    self.response(response, &produces, &at);
                }
            }
        }
        self.operation_servers(operation, at);
        true
    }

    /// The operation's own parameters and those of its path item: a body or a form becomes its
    /// `requestBody`, and the rest its `parameters`.
    ///
    /// Returns `false` when no request can be built from them.
    fn parameters(
        &mut self,
        operation: &mut Map<String, Value>,
        inherited: &[Declared],
        own: Vec<Declared>,
        consumes: &[String],
        at: &JsonPointer,
    ) -> bool {
        // The path item's parameters first, each unless the operation declares its own with the
        // same name and location; a path, query or header parameter repeated within one list is
        // left for the parameter reader.
        let kept: Vec<Declared> = inherited
            .iter()
            .filter(|inherited| !own.iter().any(|mine| mine.is_same(inherited)))
            .cloned()
            .collect();
        let mut bodies = Vec::new();
        let mut fields = Vec::new();
        let mut parameters = Vec::new();
        for declared in kept.into_iter().chain(own) {
            match declared.location() {
                "body" => bodies.push(declared),
                "formData" => fields.push(declared),
                _ => parameters.push(declared),
            }
        }

        if let Some(first) = bodies.first()
            && let Some(second) = bodies.get(1).or(fields.first())
        {
            self.ctx.report(Diagnostic::new(
                BreakageClass::QuerySerializationStyle,
                Action::Degrade,
                at.clone(),
                format!(
                    "{} and {} both declare the request body, and a request has one body; the \
                     operation is skipped",
                    first.describe(),
                    second.describe()
                ),
            ));
            return false;
        }
        if let Some(body) = bodies.pop() {
            let body = self.body(body.parameter, consumes, &at.child("requestBody"));
            operation.insert("requestBody".to_owned(), body);
        }
        if !fields.is_empty() {
            let Some(body) = self.form(&fields, consumes, at) else {
                return false;
            };
            operation.insert("requestBody".to_owned(), body);
        }
        if !parameters.is_empty() {
            let converted = parameters
                .into_iter()
                .enumerate()
                .map(|(index, declared)| {
                    let location = declared.location().to_owned();
                    let at = at.child("parameters").child(index.to_string());
                    Value::Object(self.parameter(declared.parameter, &location, &at))
                })
                .collect();
            operation.insert("parameters".to_owned(), Value::Array(converted));
        }
        true
    }

    /// The operation's own `schemes`, as servers that replace the document's.
    ///
    /// Written only where they differ from the document's, and only where a server can carry
    /// them: an absolute one, which replaces the document's server only when that is absolute too.
    fn operation_servers(&mut self, operation: &mut Map<String, Value>, at: &JsonPointer) {
        let schemes = self.ctx.at(at, |ctx| {
            typed(operation, "schemes", ctx, "an array of strings", strings)
        });
        let Some(schemes) = schemes else {
            return;
        };
        if schemes.is_empty() || schemes == self.schemes {
            return;
        }
        if self.host.is_some() && !self.schemes.is_empty() {
            operation.insert("servers".to_owned(), Value::Array(self.servers(&schemes)));
            return;
        }
        self.ctx.report(Diagnostic::new(
            BreakageClass::ServerScheme,
            Action::Degrade,
            at.child("servers"),
            "the operation declares `schemes` of its own, which only an absolute server can carry, \
             and the document's server is not one; requests use the scheme of the client's base \
             URL",
        ));
    }

    /// A path, query or header parameter, or a response header: its Swagger schema keywords move
    /// under `schema`, and its `collectionFormat` becomes a style.
    fn parameter(
        &mut self,
        mut parameter: Map<String, Value>,
        location: &str,
        at: &JsonPointer,
    ) -> Map<String, Value> {
        let format = self.ctx.at(at, |ctx| {
            typed(&mut parameter, "collectionFormat", ctx, "a string", string)
        });
        let mut schema = Map::new();
        for keyword in SCHEMA_KEYWORDS {
            if let Some(value) = parameter.remove(keyword) {
                schema.insert(keyword.to_owned(), value);
            }
        }
        if kind(&schema) == Some("file")
            && let Some(file) = schema.remove("type")
        {
            parameter.insert("type".to_owned(), file);
            self.ctx.at(at, |ctx| {
                ctx.malformed(
                    "type",
                    "a type other than `file`, which only a formData parameter can have",
                );
            });
        }
        if kind(&schema) == Some("array") {
            let format = format.as_deref().unwrap_or("csv");
            if let Some(style) = style_of(location, format).filter(|_| !nested(&schema)) {
                parameter.extend(style);
            } else {
                // A spelling no OpenAPI style can ever be, so the style table refuses it and
                // decides what the parameter costs: an optional one is left out, and a required
                // one takes its operation with it.
                let of = if nested(&schema) { "-of-arrays" } else { "" };
                parameter.insert(
                    "style".to_owned(),
                    Value::String(format!("collectionFormat-{format}{of}")),
                );
            }
        }
        if !schema.is_empty() {
            let mut schema = Value::Object(schema);
            self.schema(&mut schema, &at.child("schema"));
            parameter.insert("schema".to_owned(), schema);
        }
        parameter
    }

    /// The `body` parameter, as a request body in each media type the operation consumes.
    fn body(
        &mut self,
        mut body: Map<String, Value>,
        consumes: &[String],
        at: &JsonPointer,
    ) -> Value {
        for key in ["name", "in"] {
            body.remove(key);
        }
        let schema = body.remove("schema");
        let at = at.child("content");
        let media_types = self.media_types(consumes, schema.as_ref(), &at, "consumes");
        let content = self.content(media_types, schema.as_ref(), &at);
        body.insert("content".to_owned(), Value::Object(content));
        Value::Object(body)
    }

    /// One response, taken from the top-level `responses` when it references one there.
    fn response(&mut self, response: &mut Value, produces: &[String], at: &JsonPointer) {
        let Value::Object(map) = response else {
            return;
        };
        *map = inlined(std::mem::take(map), "responses", &self.responses);
        // A reference that names no top-level response is resolved, and reported, as any other.
        if map.contains_key("$ref") {
            return;
        }
        if let Some(Value::Object(headers)) = map.get_mut("headers") {
            for (name, header) in headers.iter_mut() {
                let at = at.child("headers").child(name.clone());
                // OpenAPI 3 ignores a response header by this name, whatever it declares.
                if name.eq_ignore_ascii_case("content-type") {
                    self.ctx.report(Diagnostic::new(
                        BreakageClass::UntypedResponseHeader,
                        Action::Warn,
                        at.clone(),
                        "a response's media type is what `produces` declares, and a \
                         `Content-Type` header declared beside it is not read, so what it \
                         constrains is not checked",
                    ));
                }
                if let Value::Object(header) = header {
                    *header = self.parameter(std::mem::take(header), "header", &at);
                }
            }
        }
        let examples = self
            .ctx
            .at(at, |ctx| typed(map, "examples", ctx, "an object", object));
        let Some(schema) = map.remove("schema") else {
            for media_type in examples.iter().flat_map(Map::keys) {
                self.ctx.report(Diagnostic::new(
                    BreakageClass::InvalidExample,
                    Action::Warn,
                    at.clone(),
                    format!(
                        "the response declares no `schema`, so it has no content for its \
                         `{media_type}` example to illustrate; the example is dropped"
                    ),
                ));
            }
            return;
        };
        let content_at = at.child("content");
        let media_types = self.media_types(produces, Some(&schema), &content_at, "produces");
        let mut content = self.content(media_types, Some(&schema), &content_at);
        for (media_type, example) in examples.into_iter().flatten() {
            if let Some(Value::Object(entry)) = content.get_mut(&media_type) {
                entry.insert("example".to_owned(), example);
                continue;
            }
            self.ctx.report(Diagnostic::new(
                BreakageClass::InvalidExample,
                Action::Warn,
                content_at.clone(),
                format!(
                    "the response gives an example for `{media_type}`, which is not a media type \
                     it is sent in; the example is dropped"
                ),
            ));
        }
        map.insert("content".to_owned(), Value::Object(content));
    }

    /// The media types a body or response is sent in: those declared, or else the one its schema
    /// fits.
    fn media_types(
        &mut self,
        declared: &[String],
        schema: Option<&Value>,
        at: &JsonPointer,
        member: &str,
    ) -> Vec<String> {
        if !declared.is_empty() {
            return declared.to_vec();
        }
        let (fallback, fits) = if schema.is_some_and(is_file) {
            ("application/octet-stream", "its schema is a file")
        } else {
            ("application/json", "nothing says otherwise")
        };
        self.ctx.report(Diagnostic::new(
            BreakageClass::UndeclaredMediaType,
            Action::Degrade,
            at.clone(),
            format!(
                "neither the operation nor the document declares `{member}`, so no media type is \
                 given for this content; it is read as `{fallback}`, because {fits}"
            ),
        ));
        vec![fallback.to_owned()]
    }

    /// One content entry per media type, each with its own copy of `schema`.
    fn content(
        &mut self,
        media_types: Vec<String>,
        schema: Option<&Value>,
        at: &JsonPointer,
    ) -> Map<String, Value> {
        let mut content = Map::new();
        for media_type in media_types {
            let mut entry = Map::new();
            if let Some(schema) = schema {
                let mut schema = schema.clone();
                self.schema(&mut schema, &at.child(media_type.clone()).child("schema"));
                entry.insert("schema".to_owned(), schema);
            }
            content.insert(media_type, Value::Object(entry));
        }
        content
    }

    /// The `formData` parameters, as a form body in each form media type that can send them.
    ///
    /// Returns `None` when none can, and the operation cannot be called.
    fn form(
        &mut self,
        fields: &[Declared],
        consumes: &[String],
        operation: &JsonPointer,
    ) -> Option<Value> {
        let at = operation.child("requestBody").child("content");
        // The first declaration of each name, which a later one does not replace in part.
        // What the form is sent as, whether it is required and every field come from these alone.
        let mut firsts: BTreeMap<&str, &Declared> = BTreeMap::new();
        let mut kept = Vec::new();
        let mut repeats = Vec::new();
        for field in fields {
            if let Some(name) = field.member("name") {
                if let Some(first) = firsts.get(name) {
                    repeats.push((name, field, *first));
                    continue;
                }
                firsts.insert(name, field);
            }
            kept.push(field);
        }
        let mut content = Map::new();
        for media_type in self.form_media_types(&kept, consumes, &at) {
            let Some(entry) = self.form_content(&kept, &media_type, &at) else {
                continue;
            };
            let properties = at.child(&media_type).child("schema").child("properties");
            for (name, repeat, first) in &repeats {
                self.ctx.report(Diagnostic::new(
                    BreakageClass::QuerySerializationStyle,
                    Action::Degrade,
                    properties.child(*name),
                    format!(
                        "{} repeats {}; the form keeps the first, its schema and whether it is \
                         required together",
                        repeat.describe(),
                        first.describe()
                    ),
                ));
            }
            content.insert(media_type, entry);
        }
        if content.is_empty() {
            self.ctx.report(Diagnostic::new(
                BreakageClass::QuerySerializationStyle,
                Action::Degrade,
                operation.clone(),
                "no form media type is left that can send every required formData parameter, so \
                 the operation is skipped",
            ));
            return None;
        }
        // Required when a form it is sent as requires a field.
        let required = content
            .values()
            .any(|entry| entry.pointer("/schema/required").is_some());
        let mut body = Map::new();
        body.insert("content".to_owned(), Value::Object(content));
        if required {
            body.insert("required".to_owned(), Value::Bool(true));
        }
        Some(Value::Object(body))
    }

    /// The form media types the operation consumes, or else the one its fields fit.
    fn form_media_types(
        &mut self,
        fields: &[&Declared],
        consumes: &[String],
        at: &JsonPointer,
    ) -> Vec<String> {
        let (mut forms, others): (Vec<String>, Vec<String>) = consumes
            .iter()
            .cloned()
            .partition(|media_type| [URLENCODED, MULTIPART].contains(&base(media_type).as_str()));
        let others: Vec<String> = others
            .iter()
            .map(|media_type| format!("`{media_type}`"))
            .collect();
        let others = others.join(", ");
        // One finding per position: what the form is not sent in, and what it is sent in instead.
        let detail = if forms.is_empty() {
            let file = fields
                .iter()
                .any(|field| kind(&field.parameter) == Some("file"));
            let (fallback, fits) = if file {
                (MULTIPART, "one of them is a file")
            } else {
                (URLENCODED, "none of them is a file")
            };
            forms.push(fallback.to_owned());
            let declared = if others.is_empty() {
                "declares no form media type".to_owned()
            } else {
                format!("consumes {others}, which cannot carry them, and no form media type")
            };
            format!(
                "the operation {declared} for its formData parameters; the form is sent as \
                 `{fallback}`, because {fits}"
            )
        } else if others.is_empty() {
            return forms;
        } else {
            format!(
                "the operation consumes {others}, which cannot carry formData parameters, so the \
                 form is not sent in it"
            )
        };
        self.ctx.report(Diagnostic::new(
            BreakageClass::UndeclaredMediaType,
            Action::Degrade,
            at.clone(),
            detail,
        ));
        forms
    }

    /// The form body in one media type: an object with a property per field.
    ///
    /// Returns `None` when a required field has no faithful encoding in this media type.
    fn form_content(
        &mut self,
        fields: &[&Declared],
        media_type: &str,
        at: &JsonPointer,
    ) -> Option<Value> {
        let multipart = base(media_type) == MULTIPART;
        let entry_at = at.child(media_type);
        let mut properties = Map::new();
        let mut required = Vec::new();
        let mut encoding = Map::new();
        for field in fields {
            let Some(name) = field.member("name") else {
                let reason = "declares no `name`, so nothing says what to call it on the wire";
                if !self.leave_out(field, reason, media_type, &entry_at, &entry_at) {
                    return None;
                }
                continue;
            };
            let property_at = entry_at.child("schema").child("properties").child(name);
            let format = field.member("collectionFormat").unwrap_or("csv");
            let field_encoding = match field_encoding(&field.parameter, format, multipart) {
                Ok(found) => found,
                Err(reason) => {
                    if !self.leave_out(field, &reason, media_type, &property_at, &entry_at) {
                        return None;
                    }
                    continue;
                }
            };
            // What is left of the parameter is what it says about its value; a member read above
            // that has another shape stays in it, for the schema reader to keep or report.
            let mut schema = field.parameter.clone();
            schema.retain(|key, value| match key.as_str() {
                "in" => false,
                "name" | "collectionFormat" => !value.is_string(),
                "required" => !value.is_boolean(),
                _ => true,
            });
            // `false` is Swagger's default, which says nothing a form loses.
            if schema.remove("allowEmptyValue") == Some(Value::Bool(true)) {
                self.ctx.report(Diagnostic::new(
                    BreakageClass::QuerySerializationStyle,
                    Action::Warn,
                    property_at.clone(),
                    "`allowEmptyValue` says what a server accepts for the field, which nothing \
                     generated reads; it is dropped",
                ));
            }
            if schema.contains_key("collectionFormat") {
                self.ctx.at(&property_at, |ctx| {
                    ctx.malformed("collectionFormat", "a string");
                });
            }
            if let Some(field_encoding) = field_encoding {
                encoding.insert(name.to_owned(), Value::Object(field_encoding));
            }
            let mut property = Value::Object(schema);
            self.schema(&mut property, &property_at);
            if field.parameter.get("required") == Some(&Value::Bool(true)) {
                required.push(Value::String(name.to_owned()));
            }
            properties.insert(name.to_owned(), property);
        }
        let mut schema = Map::new();
        schema.insert("type".to_owned(), Value::String("object".to_owned()));
        schema.insert("properties".to_owned(), Value::Object(properties));
        if !required.is_empty() {
            schema.insert("required".to_owned(), Value::Array(required));
        }
        let mut entry = Map::new();
        entry.insert("schema".to_owned(), Value::Object(schema));
        if !encoding.is_empty() {
            entry.insert("encoding".to_owned(), Value::Object(encoding));
        }
        Some(Value::Object(entry))
    }

    /// Report a form field with no faithful encoding in `media_type`, and say whether the form is
    /// still sent in it: an optional field is left out, at its property, and a required one costs
    /// the form the media type, at its entry.
    fn leave_out(
        &mut self,
        field: &Declared,
        reason: &str,
        media_type: &str,
        property_at: &JsonPointer,
        entry_at: &JsonPointer,
    ) -> bool {
        let required = field.parameter.get("required") == Some(&Value::Bool(true));
        let (at, consequence) = if required {
            (
                entry_at,
                format!("it is required, so the form is not sent as `{media_type}`"),
            )
        } else {
            (
                property_at,
                format!("it is optional, so the `{media_type}` form leaves it out"),
            )
        };
        self.ctx.report(Diagnostic::new(
            BreakageClass::QuerySerializationStyle,
            Action::Degrade,
            at.clone(),
            format!("{} {reason}; {consequence}", field.describe()),
        ));
        !required
    }

    /// Rewrite one schema and every subschema in it.
    ///
    /// Through every position the 3.0 walk reads a subschema at, `oneOf`, `anyOf` and `not`
    /// included: Swagger 2.0 has none of them, but documents use them, and OpenAPI 3.0 reads them.
    fn schema(&mut self, value: &mut Value, at: &JsonPointer) {
        // A pointer into `definitions` is a pointer into `components.schemas`.
        // Anything else in this document is a position the rewrite moves or copies, so what the
        // pointer reached is no longer where it says, and the schema accepts any value instead.
        let pointer = value
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(local_pointer);
        if let Some(pointer) = pointer {
            match pointer.tokens().split_first() {
                Some((first, rest)) if first == "definitions" && !rest.is_empty() => {
                    let rewritten = rest
                        .iter()
                        .fold(component_schemas(), |at, token| at.child(token));
                    if let Value::Object(map) = value {
                        map.insert("$ref".to_owned(), Value::String(format!("#{rewritten}")));
                    }
                }
                _ => {
                    self.ctx.report(Diagnostic::new(
                        BreakageClass::DanglingRef,
                        Action::Degrade,
                        at.clone(),
                        "`$ref` addresses a position of the Swagger document outside \
                         `definitions`, which the conversion to OpenAPI 3 moves or copies; the \
                         schema accepts any value",
                    ));
                    *value = Value::Object(Map::new());
                    return;
                }
            }
        }
        let Value::Object(map) = value else {
            return;
        };
        if let Some(&Value::Bool(nullable)) = map.get("x-nullable") {
            map.remove("x-nullable");
            if nullable {
                map.insert("nullable".to_owned(), Value::Bool(true));
            }
        }
        if kind(map) == Some("file") {
            map.insert("type".to_owned(), Value::String("string".to_owned()));
            map.insert("format".to_owned(), Value::String("binary".to_owned()));
        }
        // A discriminator of any other shape is left for the schema reader, which reports it.
        match map.get("discriminator") {
            Some(Value::String(property)) => {
                let discriminator = json!({"propertyName": property});
                map.insert("discriminator".to_owned(), discriminator);
            }
            Some(Value::Object(_)) => self.ctx.report(Diagnostic::new(
                BreakageClass::DiscriminatorEdgeCase,
                Action::Warn,
                at.child("discriminator"),
                "a Swagger 2.0 discriminator is the name of a property, and this one is an \
                 object; it is read as an OpenAPI 3 discriminator object",
            )),
            _ => {}
        }

        for key in SUBSCHEMA {
            if let Some(entry) = map.get_mut(key) {
                self.schema(entry, &at.child(key));
            }
        }
        for key in SUBSCHEMA_ARRAY {
            if let Some(Value::Array(entries)) = map.get_mut(key) {
                for (index, entry) in entries.iter_mut().enumerate() {
                    self.schema(entry, &at.child(key).child(index.to_string()));
                }
            }
        }
        for key in SUBSCHEMA_MAP {
            if let Some(Value::Object(entries)) = map.get_mut(key) {
                for (name, entry) in entries.iter_mut() {
                    self.schema(entry, &at.child(key).child(name.clone()));
                }
            }
        }
    }

    /// `definitions`, as `components.schemas`, with each string discriminator mapped.
    fn definitions(&mut self, definitions: &mut Map<String, Value>) {
        let bases: Vec<String> = definitions
            .iter()
            .filter(|(_, schema)| schema.get("discriminator").is_some_and(Value::is_string))
            .map(|(name, _)| name.clone())
            .collect();
        for (name, schema) in definitions.iter_mut() {
            self.schema(schema, &component_schemas().child(name.clone()));
        }
        for base in bases {
            self.mapping(definitions, &base);
        }
    }

    /// A Swagger discriminator's mapping, which it never writes: every definition that extends the
    /// base, by its own name.
    fn mapping(&mut self, schemas: &mut Map<String, Value>, base: &str) {
        let descendants = descendants(schemas, base);
        let composes = schemas
            .get(base)
            .is_some_and(|schema| schema.get("allOf").is_some());
        let at = component_schemas().child(base).child("discriminator");
        let Some(Value::Object(discriminator)) = schemas
            .get_mut(base)
            .and_then(|schema| schema.get_mut("discriminator"))
        else {
            return;
        };
        let property = discriminator
            .get("propertyName")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        // The base's own name is a tag Swagger allows, and no mapping can name the base: a
        // union cannot hold itself.
        // A base that composes `allOf` itself is never read as a union, which a test pins against
        // the generated types.
        // What the other findings say holds however the base is classified, as a union or not.
        let detail = match descendants.as_slice() {
            [] => return,
            [only] => format!(
                "Swagger 2.0 reads `{property}` as the name of the definition a payload is, and \
                 `{only}` is the one definition extending `{base}`; one variant makes no union, so \
                 none is generated, and the members `{only}` adds are part of no generated variant \
                 of `{base}`"
            ),
            _ if composes => format!(
                "Swagger 2.0 reads `{property}` as the name of the definition a payload is, and \
                 the mapping names the definitions extending `{base}`; `{base}` composes `allOf` \
                 itself, which is not read as a union, so no dispatch over them is generated: a \
                 payload is read as `{base}` whatever `{property}` names, and the members a \
                 descendant adds are read through `{base}`, as members it does not declare"
            ),
            _ => format!(
                "Swagger 2.0 reads `{property}` as the name of the definition a payload is, and \
                 the mapping names the definitions extending `{base}`; a payload tagged `{base}` \
                 names the base itself, which is not one of the mapping's variants"
            ),
        };
        let mapping = descendants
            .iter()
            .map(|name| {
                let target = format!("#{}", component_schemas().child(name.clone()));
                (name.clone(), Value::String(target))
            })
            .collect();
        discriminator.insert("mapping".to_owned(), Value::Object(mapping));
        self.ctx.report(Diagnostic::new(
            BreakageClass::DiscriminatorEdgeCase,
            Action::Degrade,
            at,
            detail,
        ));
    }

    /// `securityDefinitions`, as `components.securitySchemes`.
    ///
    /// A definition OpenAPI 3 has no scheme for stays under `securityDefinitions`.
    fn security_schemes(&mut self, root: &mut Map<String, Value>) -> Map<String, Value> {
        let Some(definitions) = typed(root, "securityDefinitions", self.ctx, "an object", object)
        else {
            return Map::new();
        };
        let mut schemes = Map::new();
        let mut unread = Map::new();
        for (name, definition) in definitions {
            let kind = definition
                .get("type")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let location = definition
                .get("in")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let expected = match (kind.as_deref(), location.as_deref(), definition) {
                (Some("basic"), _, Value::Object(mut scheme)) => {
                    scheme.insert("type".to_owned(), Value::String("http".to_owned()));
                    scheme.insert("scheme".to_owned(), Value::String("basic".to_owned()));
                    schemes.insert(name, Value::Object(scheme));
                    continue;
                }
                (Some("apiKey"), Some("header" | "query"), scheme) => {
                    schemes.insert(name, scheme);
                    continue;
                }
                (Some("oauth2"), _, Value::Object(scheme)) => {
                    let scheme = self.oauth2(scheme, &name);
                    schemes.insert(name, scheme);
                    continue;
                }
                (Some("apiKey"), _, definition) => {
                    unread.insert(name.clone(), definition);
                    "an `apiKey` scheme sent in a header or a query"
                }
                (_, _, definition) => {
                    unread.insert(name.clone(), definition);
                    "a `basic`, `apiKey` or `oauth2` scheme"
                }
            };
            let at = JsonPointer::root().child("securityDefinitions");
            self.ctx.at(&at, |ctx| ctx.malformed(&name, expected));
        }
        if !unread.is_empty() {
            root.insert("securityDefinitions".to_owned(), Value::Object(unread));
        }
        schemes
    }

    /// An `oauth2` definition, whose one `flow` becomes the flow of that name under `flows`.
    fn oauth2(&mut self, mut scheme: Map<String, Value>, name: &str) -> Value {
        let flow = match scheme.get("flow").and_then(Value::as_str) {
            Some("implicit") => Some("implicit"),
            Some("password") => Some("password"),
            Some("application") => Some("clientCredentials"),
            Some("accessCode") => Some("authorizationCode"),
            _ => None,
        };
        let mut flows = Map::new();
        if let Some(flow) = flow {
            scheme.remove("flow");
            let mut members = Map::new();
            for key in ["authorizationUrl", "tokenUrl", "scopes"] {
                if let Some(value) = scheme.remove(key) {
                    members.insert(key.to_owned(), value);
                }
            }
            flows.insert(flow.to_owned(), Value::Object(members));
        } else {
            self.ctx.report(Diagnostic::new(
                BreakageClass::MalformedMember,
                Action::Degrade,
                JsonPointer::root()
                    .child("components")
                    .child("securitySchemes")
                    .child(name)
                    .child("flow"),
                "`flow` should be `implicit`, `password`, `application` or `accessCode`; the \
                 scheme has no flow, so the client still sends its token as a bearer token, but \
                 where to get one and which scopes it can carry are unknown",
            ));
        }
        scheme.insert("flows".to_owned(), Value::Object(flows));
        Value::Object(scheme)
    }
}

/// The entry a reference names among the top-level parameters or responses, or the node itself
/// when it names none there.
fn inlined(
    node: Map<String, Value>,
    section: &str,
    entries: &Map<String, Value>,
) -> Map<String, Value> {
    let found = node
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(local_pointer)
        .and_then(|pointer| match pointer.tokens() {
            [first, name] if first == section => entries.get(name)?.as_object().cloned(),
            _ => None,
        });
    found.unwrap_or(node)
}

/// The definitions that extend `base` through `allOf`, directly or through one another.
fn descendants(schemas: &Map<String, Value>, base: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    loop {
        let before = found.len();
        for (name, schema) in schemas {
            if name == base || found.contains(name) {
                continue;
            }
            let extends = schema
                .get("allOf")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|branch| branch.get("$ref")?.as_str())
                // The rewritten spelling is a pointer already, and decoding it again would read
                // a definition named `A%20B` as `A B`.
                .filter_map(|reference| JsonPointer::parse(reference.strip_prefix('#')?))
                .any(|pointer| match pointer.tokens() {
                    [components, section, parent]
                        if components == "components" && section == "schemas" =>
                    {
                        parent == base || found.contains(parent)
                    }
                    _ => false,
                });
            if extends {
                found.push(name.clone());
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

/// The OpenAPI 3 `style` and `explode` members a Swagger `collectionFormat` is at a location,
/// where OpenAPI 3 has them.
///
/// A form body is a query string in the body position, so its fields answer to the query row.
fn style_of(location: &str, format: &str) -> Option<Map<String, Value>> {
    let (style, explode) = match (location, format) {
        ("query", "csv") => ("form", false),
        ("query", "multi") => ("form", true),
        ("query", "ssv") => ("spaceDelimited", false),
        ("query", "pipes") => ("pipeDelimited", false),
        ("path" | "header", "csv") => ("simple", false),
        _ => return None,
    };
    let mut members = Map::new();
    members.insert("style".to_owned(), Value::String(style.to_owned()));
    members.insert("explode".to_owned(), Value::Bool(explode));
    Some(members)
}

/// The `encoding` entry a form field needs in a multipart or a urlencoded body, or why it has no
/// faithful encoding there.
fn field_encoding(
    field: &Map<String, Value>,
    format: &str,
    multipart: bool,
) -> Result<Option<Map<String, Value>>, String> {
    let array = kind(field) == Some("array");
    if multipart {
        // A multipart body sends an array as one part per element, which is what `multi` says, and
        // a part holds no array of its own.
        if array && format != "multi" {
            return Err(format!(
                "is an array with `collectionFormat: {format}`, and a multipart body sends an \
                 array as one part per element"
            ));
        }
        if array && nested(field) {
            return Err(
                "is an array of arrays, and a multipart part cannot hold an array".to_owned(),
            );
        }
        return Ok(None);
    }
    if kind(field) == Some("file") {
        return Err("is a file, which a urlencoded body cannot carry".to_owned());
    }
    if !array {
        return Ok(None);
    }
    if nested(field) {
        return Err(
            "is an array of arrays, which a urlencoded body has no encoding for".to_owned(),
        );
    }
    style_of("query", format).map(Some).ok_or_else(|| {
        format!(
            "is an array with `collectionFormat: {format}`, which a urlencoded body has no \
             encoding for"
        )
    })
}

fn string(value: Value, _: &mut Ctx) -> Result<String, Value> {
    match value {
        Value::String(text) => Ok(text),
        other => Err(other),
    }
}

fn strings(value: Value, _: &mut Ctx) -> Result<Vec<String>, Value> {
    match value {
        Value::Array(items) if items.iter().all(Value::is_string) => Ok(items
            .into_iter()
            .filter_map(|item| match item {
                Value::String(text) => Some(text),
                // Unreachable: the guard above checked every element.
                _ => None,
            })
            .collect()),
        other => Err(other),
    }
}

fn object(value: Value, _: &mut Ctx) -> Result<Map<String, Value>, Value> {
    match value {
        Value::Object(map) => Ok(map),
        other => Err(other),
    }
}

fn kind(schema: &Map<String, Value>) -> Option<&str> {
    schema.get("type").and_then(Value::as_str)
}

/// Whether an array's elements are arrays too.
fn nested(schema: &Map<String, Value>) -> bool {
    schema
        .get("items")
        .and_then(Value::as_object)
        .is_some_and(|items| kind(items) == Some("array"))
}

/// Whether a Swagger schema is a file: `type: file`, or the binary string it becomes.
fn is_file(schema: &Value) -> bool {
    schema.as_object().is_some_and(|schema| match kind(schema) {
        Some("file") => true,
        Some("string") => schema.get("format").and_then(Value::as_str) == Some("binary"),
        _ => false,
    })
}

/// A media type without its parameters, lowercased.
fn base(media_type: &str) -> String {
    media_type
        .split(';')
        .next()
        .unwrap_or(media_type)
        .trim()
        .to_ascii_lowercase()
}

/// Where `components.schemas` is.
fn component_schemas() -> JsonPointer {
    JsonPointer::root().child("components").child("schemas")
}

/// The position a reference names in this document, read as RFC 6901 §6 says: the fragment's
/// percent-encoding is decoded before its pointer is.
///
/// `None` for a reference into another document, and for one that is not a JSON Pointer.
fn local_pointer(reference: &str) -> Option<JsonPointer> {
    let fragment = reference.strip_prefix('#')?;
    JsonPointer::parse(&percent_decoded(fragment)?)
}

/// `text` with each `%` escape replaced by the byte it stands for, when the result is UTF-8.
fn percent_decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        let escaped = match tail {
            [high, low, ..] if first == b'%' => hex(*high)
                .zip(hex(*low))
                .map(|(high, low)| (high << 4) | low),
            _ => None,
        };
        if let Some(byte) = escaped {
            bytes.push(byte);
            rest = tail.get(2..).unwrap_or_default();
        } else {
            bytes.push(first);
            rest = tail;
        }
    }
    String::from_utf8(bytes).ok()
}

fn hex(digit: u8) -> Option<u8> {
    char::from(digit)
        .to_digit(16)
        .and_then(|value| u8::try_from(value).ok())
}

#[cfg(test)]
mod tests {
    use camino::Utf8Path;
    use color_eyre::eyre::{self, OptionExt as _};
    use serde_json::{Value, json};

    use super::upgrade;
    use crate::diag::{Ctx, Diagnostic};
    use crate::{Accept, Action, BreakageClass, Config, Deny, JsonPointer, generate};

    /// Rewrite a Swagger 2.0 document, keeping what the rewrite said about it.
    fn upgraded(document: Value) -> eyre::Result<(Value, Vec<Diagnostic>)> {
        let Value::Object(root) = document else {
            eyre::bail!("a document is an object");
        };
        let mut ctx = Ctx::new();
        let converted = upgrade(root, &mut ctx);
        Ok((Value::Object(converted), ctx.into_diagnostics()))
    }

    /// Each diagnostic as its action, class and locations, which is what these tests pin.
    fn found(diagnostics: &[Diagnostic]) -> Vec<String> {
        diagnostics
            .iter()
            .map(|found| {
                let locations: Vec<String> = std::iter::once(found.location())
                    .chain(found.related())
                    .map(ToString::to_string)
                    .collect();
                format!(
                    "{}: {} at {}",
                    found.action(),
                    found.class(),
                    locations.join(", ")
                )
            })
            .collect()
    }

    /// A Swagger 2.0 document with these paths.
    fn with_paths(paths: &Value) -> Value {
        json!({"swagger": "2.0", "info": {"title": "t", "version": "1"}, "paths": paths})
    }

    /// The declaration `head` opens in generated source, up to its closing brace.
    fn declaration<'a>(source: &'a str, head: &str) -> eyre::Result<&'a str> {
        let start = source
            .find(head)
            .ok_or_else(|| eyre::eyre!("no `{head}` in the generated source"))?;
        let indent = source[..start].rsplit('\n').next().unwrap_or_default();
        let end = source[start..]
            .find(&format!("\n{indent}}}"))
            .ok_or_eyre("the declaration is not closed")?;
        Ok(&source[start..start + end])
    }

    #[test_util::test]
    fn definitions_are_component_schemas_and_references_follow_them() {
        let (converted, diagnostics) = upgraded(json!({
            "swagger": "2.0",
            "paths": {},
            "definitions": {
                "Pet": {"type": "object", "properties": {
                    "owner": {"$ref": "#/definitions/My%20Owner"},
                    "tag": {"$ref": "#/definitions/a~1b"},
                    "name": {"$ref": "#/definitions/Named/properties/name"},
                    "shared": {"$ref": "#/parameters/limit/schema"},
                    "remote": {"$ref": "common.yaml#/definitions/Remote"},
                }},
            },
        }))?;
        // A fragment's percent-encoding is decoded before its pointer is, and the pointer is
        // written back in the escaped form the resolver reads.
        assert_eq!(
            converted["components"]["schemas"]["Pet"]["properties"],
            json!({
                "owner": {"$ref": "#/components/schemas/My Owner"},
                "tag": {"$ref": "#/components/schemas/a~1b"},
                "name": {"$ref": "#/components/schemas/Named/properties/name"},
                "shared": {},
                "remote": {"$ref": "common.yaml#/definitions/Remote"},
            })
        );
        // A pointer outside `definitions` names a position the rewrite moves, so it is cut
        // rather than left to reach whatever ends up there; another document's is left for
        // resolution to report.
        assert_eq!(
            found(&diagnostics),
            ["degrade: dangling-ref at /components/schemas/Pet/properties/shared"]
        );
        assert_eq!(converted.get("definitions"), None);
        assert_eq!(converted["openapi"], json!("3.0.3"));
    }

    #[test_util::test]
    fn swagger_schema_keywords_become_their_openapi_3_spelling() {
        let (converted, _) = upgraded(json!({
            "swagger": "2.0",
            "paths": {},
            "definitions": {"Thing": {
                "type": "object",
                "x-nullable": true,
                "properties": {
                    "upload": {"type": "file"},
                    "kept": {"type": "string", "x-nullable": false},
                    "list": {"type": "array", "items": {"type": "integer", "x-nullable": true}},
                },
                "additionalProperties": {"type": "string", "x-nullable": true},
                "oneOf": [{"type": "string", "x-nullable": true}],
            }},
        }))?;
        assert_eq!(
            converted["components"]["schemas"]["Thing"],
            json!({
                "type": "object",
                "nullable": true,
                "properties": {
                    "upload": {"type": "string", "format": "binary"},
                    "kept": {"type": "string"},
                    "list": {"type": "array", "items": {"type": "integer", "nullable": true}},
                },
                "additionalProperties": {"type": "string", "nullable": true},
                "oneOf": [{"type": "string", "nullable": true}],
            })
        );
    }

    #[test_util::test]
    fn a_string_discriminator_maps_every_definition_extending_its_base() {
        let (converted, diagnostics) = upgraded(json!({
            "swagger": "2.0",
            "paths": {},
            "definitions": {
                "Pet": {"type": "object", "discriminator": "kind", "properties": {"kind": {"type": "string"}}},
                "Cat": {"allOf": [{"$ref": "#/definitions/Pet"}, {"type": "object"}]},
                // Through `Cat`, so a descendant of the base as well.
                "Lion": {"allOf": [{"$ref": "#/definitions/Cat"}]},
                "Toy": {"type": "object", "discriminator": {"propertyName": "shape"}},
            },
        }))?;
        let schemas = &converted["components"]["schemas"];
        assert_eq!(
            schemas["Pet"]["discriminator"],
            json!({"propertyName": "kind", "mapping": {
                "Cat": "#/components/schemas/Cat",
                "Lion": "#/components/schemas/Lion",
            }})
        );
        // A discriminator already in OpenAPI 3's shape is kept as written, and said to be read as
        // one, since Swagger 2.0 has no such shape.
        assert_eq!(
            schemas["Toy"]["discriminator"],
            json!({"propertyName": "shape"})
        );
        assert_eq!(
            found(&diagnostics),
            [
                "warn: discriminator-edge-case at /components/schemas/Toy/discriminator",
                "degrade: discriminator-edge-case at /components/schemas/Pet/discriminator",
            ]
        );
    }

    /// A definition named `A%20B` is referenced as `#/definitions/A%2520B`, and its rewritten
    /// reference names it as it is spelled, which is not `A B`.
    #[test_util::test]
    fn a_rewritten_reference_is_not_decoded_twice() {
        let (converted, diagnostics) = upgraded(json!({
            "swagger": "2.0",
            "paths": {},
            "definitions": {
                "A B": {"type": "object", "discriminator": "kind"},
                "A%20B": {"type": "object"},
                "Child": {"allOf": [{"$ref": "#/definitions/A%2520B"}]},
            },
        }))?;
        let schemas = &converted["components"]["schemas"];
        assert_eq!(
            schemas["Child"]["allOf"][0],
            json!({"$ref": "#/components/schemas/A%20B"})
        );
        // `Child` extends `A%20B`, so `A B` has no descendant to map.
        assert_eq!(
            schemas["A B"]["discriminator"],
            json!({"propertyName": "kind"})
        );
        assert_eq!(diagnostics, []);
    }

    #[test_util::test]
    fn servers_come_from_the_host_the_base_path_and_the_schemes() {
        for (members, servers, lost) in [
            (
                json!({"host": "h", "basePath": "/v1", "schemes": ["https", "http"]}),
                json!([{"url": "https://h/v1"}, {"url": "http://h/v1"}]),
                false,
            ),
            // No scheme is the scheme the document is served over.
            (json!({"host": "h"}), json!([{"url": "//h/"}]), false),
            (json!({"basePath": "/v1"}), json!([{"url": "/v1"}]), false),
            (
                json!({"basePath": "/v1", "schemes": ["https"]}),
                json!([{"url": "/v1"}]),
                true,
            ),
            (json!({}), Value::Null, false),
        ] {
            let mut document = with_paths(&json!({}));
            for (key, value) in members.as_object().into_iter().flatten() {
                document[key] = value.clone();
            }
            let (converted, diagnostics) = upgraded(document)?;
            assert_eq!(converted["servers"], servers, "{members}");
            let expected: &[&str] = if lost {
                &["degrade: server-scheme at /servers"]
            } else {
                &[]
            };
            assert_eq!(found(&diagnostics), expected, "{members}");
        }
    }

    #[test_util::test]
    fn an_operations_schemes_replace_the_documents_servers_where_they_can() {
        let operations = json!({"/a": {
            "get": {"schemes": ["http"], "responses": {}},
            "put": {"schemes": ["https"], "responses": {}},
        }});
        let mut absolute = with_paths(&operations);
        absolute["host"] = json!("h");
        absolute["schemes"] = json!(["https"]);
        let (converted, diagnostics) = upgraded(absolute)?;
        let item = &converted["paths"]["/a"];
        assert_eq!(item["get"]["servers"], json!([{"url": "http://h/"}]));
        // The same schemes as the document's say nothing an operation needs a server for.
        assert_eq!(item["put"].get("servers"), None);
        assert_eq!(diagnostics, []);

        // Without a host there is no absolute server to replace the document's with.
        let mut relative = with_paths(&operations);
        relative["basePath"] = json!("/v1");
        let (converted, diagnostics) = upgraded(relative)?;
        assert_eq!(converted["paths"]["/a"]["get"].get("servers"), None);
        assert_eq!(
            found(&diagnostics),
            ["degrade: server-scheme at /paths/~1a/get/servers, /paths/~1a/put/servers"]
        );
    }

    #[test_util::test]
    fn parameter_keywords_move_under_schema_and_collection_formats_become_styles() {
        let array = |name: &str, location: &str, format: Option<&str>| {
            let mut parameter =
                json!({"name": name, "in": location, "type": "array", "items": {"type": "string"}});
            if let Some(format) = format {
                parameter["collectionFormat"] = json!(format);
            }
            parameter
        };
        let (converted, diagnostics) = upgraded(with_paths(&json!({"/a/{p}": {"get": {
            "parameters": [
                {"name": "limit", "in": "query", "description": "d", "required": true,
                 "type": "integer", "format": "int32", "maximum": 9, "x-nullable": true, "x-vendor": 1},
                array("csv", "query", None),
                array("multi", "query", Some("multi")),
                array("ssv", "query", Some("ssv")),
                array("pipes", "query", Some("pipes")),
                array("p", "path", Some("csv")),
                array("X-List", "header", None),
                array("tsv", "query", Some("tsv")),
                array("H-Ssv", "header", Some("ssv")),
                {"name": "grid", "in": "query", "type": "array",
                 "items": {"type": "array", "items": {"type": "string"}}},
            ],
            "responses": {},
        }}})))?;
        let parameters = &converted["paths"]["/a/{p}"]["get"]["parameters"];
        assert_eq!(
            parameters[0],
            json!({
                "name": "limit", "in": "query", "description": "d", "required": true, "x-vendor": 1,
                "schema": {"type": "integer", "format": "int32", "maximum": 9, "nullable": true},
            })
        );
        let styles: Vec<Value> = parameters
            .as_array()
            .into_iter()
            .flatten()
            .skip(1)
            .map(|parameter| json!({"style": parameter["style"], "explode": parameter["explode"]}))
            .collect();
        assert_eq!(
            styles,
            [
                json!({"style": "form", "explode": false}),
                json!({"style": "form", "explode": true}),
                json!({"style": "spaceDelimited", "explode": false}),
                json!({"style": "pipeDelimited", "explode": false}),
                json!({"style": "simple", "explode": false}),
                json!({"style": "simple", "explode": false}),
                // What OpenAPI 3 has no style for is spelled as no style can ever be, so the
                // style table refuses it and decides what the parameter costs.
                json!({"style": "collectionFormat-tsv", "explode": null}),
                json!({"style": "collectionFormat-ssv", "explode": null}),
                json!({"style": "collectionFormat-csv-of-arrays", "explode": null}),
            ]
        );
        assert_eq!(diagnostics, []);
    }

    #[test_util::test]
    fn path_level_and_top_level_parameters_are_copied_into_each_operation() {
        let mut document = with_paths(&json!({"/a": {
            "parameters": [
                {"$ref": "#/parameters/Page"},
                {"name": "q", "in": "query", "type": "string"},
            ],
            "get": {
                "parameters": [
                    {"name": "q", "in": "query", "type": "integer"},
                    {"$ref": "#/parameters/Missing"},
                ],
                "responses": {},
            },
            "delete": {"responses": {}},
        }}));
        document["parameters"] =
            json!({"Page": {"name": "page", "in": "query", "type": "integer"}});
        let (converted, diagnostics) = upgraded(document)?;
        let item = &converted["paths"]["/a"];
        assert_eq!(item.get("parameters"), None);
        // The operation's own `q` replaces the path item's, and a reference that names no
        // top-level parameter is left for resolution to report.
        assert_eq!(
            item["get"]["parameters"],
            json!([
                {"name": "page", "in": "query", "schema": {"type": "integer"}},
                {"name": "q", "in": "query", "schema": {"type": "integer"}},
                {"$ref": "#/parameters/Missing"},
            ])
        );
        assert_eq!(
            item["delete"]["parameters"],
            json!([
                {"name": "page", "in": "query", "schema": {"type": "integer"}},
                {"name": "q", "in": "query", "schema": {"type": "string"}},
            ])
        );
        assert_eq!(diagnostics, []);
    }

    /// An operation's list that is not one of parameters is left for the parameter reader, and
    /// nothing the path item declares is merged over it.
    #[test_util::test]
    fn a_malformed_parameter_list_is_kept_and_inherits_nothing() {
        let (converted, diagnostics) = upgraded(with_paths(&json!({"/a": {
            "parameters": [{"name": "q", "in": "query", "type": "string"}],
            "get": {"parameters": [42, {"name": "p", "in": "query", "type": "string"}], "responses": {}},
        }})))?;
        assert_eq!(
            converted["paths"]["/a"]["get"]["parameters"],
            json!([42, {"name": "p", "in": "query", "type": "string"}])
        );
        assert_eq!(
            found(&diagnostics),
            ["degrade: malformed-member at /paths/~1a/get/parameters"]
        );
    }

    /// A form field declared twice keeps its first declaration whole: its schema and whether it
    /// is required come from the same parameter.
    #[test_util::test]
    fn a_repeated_form_field_keeps_its_first_declaration() {
        let (converted, diagnostics) = upgraded(with_paths(&json!({"/a": {"post": {
            "consumes": ["application/x-www-form-urlencoded"],
            "parameters": [
                {"name": "note", "in": "formData", "type": "string"},
                {"name": "note", "in": "formData", "type": "integer", "required": true},
            ],
            "responses": {},
        }}})))?;
        assert_eq!(
            converted["paths"]["/a"]["post"]["requestBody"],
            json!({"content": {"application/x-www-form-urlencoded": {"schema": {
                "type": "object",
                "properties": {"note": {"type": "string"}},
            }}}})
        );
        assert_eq!(
            found(&diagnostics),
            ["degrade: query-serialization-style at \
              /paths/~1a/post/requestBody/content/application~1x-www-form-urlencoded/schema/properties/note"]
        );
        assert!(
            diagnostics[0]
                .detail()
                .contains("`/paths/~1a/post/parameters/1`")
                && diagnostics[0]
                    .detail()
                    .contains("`/paths/~1a/post/parameters/0`"),
            "{}",
            diagnostics[0].detail()
        );
    }

    /// A repeat the form does not keep has no say in how it is sent: a later `type: file`
    /// declaration of a string field does not make the form multipart, which cannot send the
    /// required CSV field.
    #[test_util::test]
    fn a_repeated_form_field_does_not_choose_the_media_type() {
        let (converted, diagnostics) = upgraded(with_paths(&json!({"/a": {"post": {
            "parameters": [
                {"name": "note", "in": "formData", "type": "string"},
                {"name": "note", "in": "formData", "type": "file"},
                {"name": "tags", "in": "formData", "type": "array", "items": {"type": "string"},
                 "collectionFormat": "csv", "required": true},
            ],
            "responses": {},
        }}})))?;
        // The operation survives, sent as the urlencoded form its kept fields fit.
        assert_eq!(
            converted["paths"]["/a"]["post"]["requestBody"],
            json!({"required": true, "content": {"application/x-www-form-urlencoded": {
                "schema": {
                    "type": "object",
                    "required": ["tags"],
                    "properties": {
                        "note": {"type": "string"},
                        "tags": {"type": "array", "items": {"type": "string"}},
                    },
                },
                "encoding": {"tags": {"style": "form", "explode": false}},
            }}})
        );
        assert_eq!(
            found(&diagnostics),
            [
                "degrade: undeclared-media-type at /paths/~1a/post/requestBody/content",
                "degrade: query-serialization-style at \
                 /paths/~1a/post/requestBody/content/application~1x-www-form-urlencoded/schema/properties/note",
            ]
        );
        assert!(
            diagnostics[0].detail().contains("none of them is a file"),
            "{}",
            diagnostics[0].detail()
        );
    }

    #[test_util::test]
    fn a_member_the_rewrite_reads_stays_where_it_was_when_it_is_malformed() {
        let mut document = with_paths(&json!({"/a": {
            "get": {
                "produces": "application/json",
                "parameters": [{"name": "f", "in": "query", "type": "file"}],
                "responses": {},
            },
            "post": {
                "consumes": ["application/x-www-form-urlencoded"],
                "parameters": [{"name": "tags", "in": "formData", "type": "array", "collectionFormat": 5}],
                "responses": {},
            },
        }}));
        document["consumes"] = json!("application/json");
        let (converted, diagnostics) = upgraded(document)?;
        let item = &converted["paths"]["/a"];
        assert_eq!(converted["consumes"], json!("application/json"));
        assert_eq!(item["get"]["produces"], json!("application/json"));
        assert_eq!(
            item["get"]["parameters"],
            json!([{"name": "f", "in": "query", "type": "file"}])
        );
        // A form field moves into the form, and what it holds that the rewrite cannot read moves
        // with it; the field is read as though it had no `collectionFormat`.
        let form = &item["post"]["requestBody"]["content"]["application/x-www-form-urlencoded"];
        assert_eq!(
            form["schema"]["properties"]["tags"]["collectionFormat"],
            json!(5)
        );
        assert_eq!(
            form["encoding"],
            json!({"tags": {"style": "form", "explode": false}})
        );
        assert_eq!(
            found(&diagnostics),
            [
                "degrade: malformed-member at /consumes",
                "degrade: malformed-member at /paths/~1a/get/produces",
                "degrade: malformed-member at /paths/~1a/get/parameters/0/type",
                "degrade: malformed-member at /paths/~1a/post/requestBody/content/application~1x-www-form-urlencoded/schema/properties/tags/collectionFormat",
            ]
        );
    }

    #[test_util::test]
    fn a_body_parameter_is_the_request_body_in_each_media_type_consumed() {
        let body = |schema: Value| json!([{"name": "b", "in": "body", "required": true, "description": "d", "schema": schema}]);
        let pet = json!({"$ref": "#/definitions/Pet"});
        let mut document = with_paths(&json!({"/a": {
            "post": {"parameters": body(pet.clone()), "responses": {}},
            "put": {"consumes": ["application/merge-patch+json"], "parameters": body(pet.clone()), "responses": {}},
            "patch": {"consumes": [], "parameters": body(pet), "responses": {}},
            "delete": {"consumes": [], "parameters": body(json!({"type": "file"})), "responses": {}},
        }}));
        document["consumes"] = json!(["application/json", "text/plain"]);
        let (converted, diagnostics) = upgraded(document)?;
        let item = &converted["paths"]["/a"];
        let content = |method: &str| item[method]["requestBody"]["content"].clone();
        let referenced = json!({"schema": {"$ref": "#/components/schemas/Pet"}});
        assert_eq!(
            item["post"]["requestBody"],
            json!({"required": true, "description": "d", "content": {
                "application/json": referenced,
                "text/plain": referenced,
            }})
        );
        assert_eq!(
            content("put"),
            json!({"application/merge-patch+json": referenced})
        );
        // An empty list clears the document's, and the body is read in what its schema fits.
        assert_eq!(content("patch"), json!({"application/json": referenced}));
        assert_eq!(
            content("delete"),
            json!({"application/octet-stream": {"schema": {"type": "string", "format": "binary"}}})
        );
        assert_eq!(
            found(&diagnostics),
            [
                "degrade: undeclared-media-type at /paths/~1a/delete/requestBody/content",
                "degrade: undeclared-media-type at /paths/~1a/patch/requestBody/content",
            ]
        );
    }

    #[test_util::test]
    fn form_data_parameters_are_a_form_body_in_each_form_media_type() {
        let (converted, diagnostics) = upgraded(with_paths(&json!({"/a": {"post": {
            "consumes": ["application/x-www-form-urlencoded", "multipart/form-data"],
            "parameters": [
                {"name": "text", "in": "formData", "required": true, "type": "string",
                 "description": "d", "allowEmptyValue": true},
                {"name": "labels", "in": "formData", "type": "array", "items": {"type": "string"},
                 "collectionFormat": "multi", "allowEmptyValue": false},
            ],
            "responses": {},
        }}})))?;
        let schema = json!({
            "type": "object",
            "required": ["text"],
            "properties": {
                "text": {"type": "string", "description": "d"},
                "labels": {"type": "array", "items": {"type": "string"}},
            },
        });
        assert_eq!(
            converted["paths"]["/a"]["post"]["requestBody"],
            json!({"required": true, "content": {
                "application/x-www-form-urlencoded": {
                    "schema": schema,
                    "encoding": {"labels": {"style": "form", "explode": true}},
                },
                "multipart/form-data": {"schema": schema},
            }})
        );
        // `allowEmptyValue` is dropped from both forms, and only the `true` that says something is
        // reported, at both properties of its field.
        assert_eq!(
            found(&diagnostics),
            ["warn: query-serialization-style at \
                 /paths/~1a/post/requestBody/content/application~1x-www-form-urlencoded/schema/properties/text, \
                 /paths/~1a/post/requestBody/content/multipart~1form-data/schema/properties/text"]
        );
    }

    #[test_util::test]
    fn a_form_field_with_no_faithful_encoding_costs_what_it_must() {
        let field = |name: &str, required: bool, format: &str| {
            json!({"name": name, "in": "formData", "required": required, "type": "array",
                   "items": {"type": "string"}, "collectionFormat": format})
        };
        let both = json!(["application/x-www-form-urlencoded", "multipart/form-data"]);
        let grid = json!({"name": "grid", "in": "formData", "type": "array", "collectionFormat": "multi",
                          "items": {"type": "array", "items": {"type": "string"}}});
        let (converted, diagnostics) = upgraded(with_paths(&json!({
            // Optional: a multipart body sends an array only one part per element, a field with
            // no name has nothing to be called on the wire, and an array of arrays fits neither
            // body.
            "/optional": {"post": {
                "consumes": both,
                "parameters": [field("tags", false, "csv"), {"in": "formData", "type": "string"}, grid],
                "responses": {},
            }},
            // Required, and neither body has a `tsv`.
            "/required": {"post": {"consumes": both, "parameters": [field("tabs", true, "tsv")], "responses": {}}},
        })))?;
        let paths = &converted["paths"];
        let content = &paths["/optional"]["post"]["requestBody"]["content"];
        assert_eq!(
            content["multipart/form-data"]["schema"]["properties"],
            json!({})
        );
        assert_eq!(
            content["application/x-www-form-urlencoded"]["encoding"],
            json!({"tags": {"style": "form", "explode": false}})
        );
        // No media type can send it, so neither can the operation be called.
        assert_eq!(paths["/required"].get("post"), None);
        // A field left out is reported at the property it would have been, and a form not sent
        // at the media type it would have been sent as.
        let content = "requestBody/content";
        let urlencoded = "application~1x-www-form-urlencoded";
        let multipart = "multipart~1form-data";
        assert_eq!(
            found(&diagnostics),
            [
                format!(
                    "degrade: query-serialization-style at /paths/~1optional/post/{content}/{urlencoded}"
                ),
                format!(
                    "degrade: query-serialization-style at /paths/~1optional/post/{content}/{urlencoded}/schema/properties/grid"
                ),
                format!(
                    "degrade: query-serialization-style at /paths/~1optional/post/{content}/{multipart}/schema/properties/tags"
                ),
                format!(
                    "degrade: query-serialization-style at /paths/~1optional/post/{content}/{multipart}"
                ),
                format!(
                    "degrade: query-serialization-style at /paths/~1optional/post/{content}/{multipart}/schema/properties/grid"
                ),
                format!(
                    "degrade: query-serialization-style at /paths/~1required/post/{content}/{urlencoded}"
                ),
                format!(
                    "degrade: query-serialization-style at /paths/~1required/post/{content}/{multipart}"
                ),
                "degrade: query-serialization-style at /paths/~1required/post".to_owned(),
            ]
        );
    }

    /// A field one form leaves out is a finding of its own, so accepting one leaves the other's
    /// for review.
    #[test_util::test]
    fn each_field_a_form_leaves_out_is_accepted_on_its_own() {
        let field = |name: &str| json!({"name": name, "in": "formData", "type": "array", "items": {"type": "string"}});
        let document = with_paths(&json!({"/notes": {"post": {
            "operationId": "addNote",
            "consumes": ["multipart/form-data"],
            "parameters": [field("tags"), field("labels")],
            "responses": {"204": {"description": "done"}},
        }}}));
        let property = |name: &str| {
            JsonPointer::root()
                .child("paths")
                .child("/notes")
                .child("post")
                .child("requestBody")
                .child("content")
                .child("multipart/form-data")
                .child("schema")
                .child("properties")
                .child(name)
        };
        let config = Config {
            deny: Deny {
                accept: vec![Accept {
                    class: BreakageClass::QuerySerializationStyle,
                    action: Action::Degrade,
                    at: property("tags"),
                    reason: None,
                }],
                ..Deny::default()
            },
            ..Config::default()
        };
        let output = generate(&serde_json::to_vec(&document)?, &config)?;
        let accepted = |name: &str| {
            output
                .diagnostics
                .iter()
                .find(|found| found.location() == &property(name))
                .map(Diagnostic::accepted)
        };
        assert_eq!(accepted("tags"), Some(true));
        assert_eq!(accepted("labels"), Some(false));
    }

    #[test_util::test]
    fn a_form_is_sent_in_a_form_media_type_whatever_the_operation_consumes() {
        let (converted, diagnostics) = upgraded(with_paths(&json!({
            "/text": {"post": {
                "consumes": ["application/json"],
                "parameters": [{"name": "note", "in": "formData", "type": "string"}],
                "responses": {},
            }},
            "/file": {"post": {
                "parameters": [{"name": "photo", "in": "formData", "type": "file"}],
                "responses": {},
            }},
        })))?;
        let media_types = |route: &str| -> Vec<String> {
            converted["paths"][route]["post"]["requestBody"]["content"]
                .as_object()
                .into_iter()
                .flat_map(serde_json::Map::keys)
                .cloned()
                .collect()
        };
        assert_eq!(media_types("/text"), ["application/x-www-form-urlencoded"]);
        assert_eq!(media_types("/file"), ["multipart/form-data"]);
        // The declared JSON is named, in the one finding, as what the form is not sent in.
        assert_eq!(
            found(&diagnostics),
            [
                "degrade: undeclared-media-type at /paths/~1file/post/requestBody/content",
                "degrade: undeclared-media-type at /paths/~1text/post/requestBody/content",
            ]
        );
        assert!(
            diagnostics[1]
                .detail()
                .contains("consumes `application/json`, which cannot carry")
                && diagnostics[1]
                    .detail()
                    .contains("sent as `application/x-www-form-urlencoded`"),
            "{}",
            diagnostics[1].detail()
        );
    }

    #[test_util::test]
    fn an_operation_declaring_two_bodies_is_removed() {
        let (converted, diagnostics) = upgraded(with_paths(&json!({"/a": {
            "parameters": [{"name": "inherited", "in": "body", "schema": {}}],
            "put": {"parameters": [{"name": "own", "in": "body", "schema": {}}], "responses": {}},
            "post": {"parameters": [{"name": "field", "in": "formData", "type": "string"}], "responses": {}},
        }})))?;
        assert_eq!(converted["paths"]["/a"], json!({}));
        assert_eq!(
            found(&diagnostics),
            [
                "degrade: query-serialization-style at /paths/~1a/put",
                "degrade: query-serialization-style at /paths/~1a/post",
            ]
        );
        assert!(
            diagnostics[0]
                .detail()
                .contains("`inherited` body parameter of `/paths/~1a/parameters/0`")
                && diagnostics[0]
                    .detail()
                    .contains("`own` body parameter of `/paths/~1a/put/parameters/0`"),
            "{}",
            diagnostics[0].detail()
        );
    }

    #[test_util::test]
    fn a_response_schema_is_content_in_each_media_type_produced() {
        let mut document = with_paths(&json!({"/a": {
            "get": {
                "produces": ["application/json", "text/plain"],
                "responses": {
                    "200": {
                        "description": "ok",
                        "schema": {"type": "string"},
                        "headers": {
                            "X-Ids": {"type": "array", "items": {"type": "integer"}},
                            "X-Tabs": {"type": "array", "items": {"type": "string"}, "collectionFormat": "tsv"},
                            "content-type": {"type": "string", "enum": ["text/plain"]},
                        },
                        "examples": {"application/json": "a", "application/xml": "<a/>"},
                    },
                    "404": {"$ref": "#/responses/NotFound"},
                },
            },
            "put": {"responses": {"404": {"$ref": "#/responses/NotFound"}}},
        }}));
        document["produces"] = json!(["application/json"]);
        document["responses"] = json!({"NotFound": {
            "description": "gone",
            "examples": {"application/json": {"message": "gone"}},
        }});
        let (converted, diagnostics) = upgraded(document)?;
        let item = &converted["paths"]["/a"];
        assert_eq!(
            item["get"]["responses"]["200"],
            json!({
                "description": "ok",
                "headers": {
                    "X-Ids": {"style": "simple", "explode": false, "schema": {"type": "array", "items": {"type": "integer"}}},
                    "X-Tabs": {"style": "collectionFormat-tsv", "schema": {"type": "array", "items": {"type": "string"}}},
                    "content-type": {"schema": {"type": "string", "enum": ["text/plain"]}},
                },
                "content": {
                    "application/json": {"schema": {"type": "string"}, "example": "a"},
                    "text/plain": {"schema": {"type": "string"}},
                },
            })
        );
        // A response without a schema has no content, whatever is produced, and a copy of a
        // top-level response is reported at each place it is copied to.
        // A `Content-Type` header, which OpenAPI 3 does not read, is kept and said to be unread.
        assert_eq!(
            item["put"]["responses"]["404"],
            json!({"description": "gone"})
        );
        assert_eq!(
            found(&diagnostics),
            [
                "warn: untyped-response-header at /paths/~1a/get/responses/200/headers/content-type",
                "warn: invalid-example at /paths/~1a/get/responses/200/content",
                "warn: invalid-example at /paths/~1a/get/responses/404, /paths/~1a/put/responses/404",
            ]
        );
    }

    #[test_util::test]
    fn security_definitions_are_security_schemes() {
        let mut document = with_paths(&json!({}));
        document["securityDefinitions"] = json!({
            "basic": {"type": "basic", "description": "d"},
            "header": {"type": "apiKey", "name": "X-Key", "in": "header"},
            "cookie": {"type": "apiKey", "name": "key", "in": "cookie"},
            "implicit": {"type": "oauth2", "flow": "implicit", "authorizationUrl": "https://a", "scopes": {}},
            "password": {"type": "oauth2", "flow": "password", "tokenUrl": "https://t", "scopes": {}},
            "application": {"type": "oauth2", "flow": "application", "tokenUrl": "https://t", "scopes": {}},
            "code": {"type": "oauth2", "flow": "accessCode", "authorizationUrl": "https://a",
                     "tokenUrl": "https://t", "scopes": {"read": "r"}},
            "unknown-flow": {"type": "oauth2", "flow": "device", "scopes": {}},
            "unknown-type": {"type": "openIdConnect"},
        });
        let (converted, diagnostics) = upgraded(document)?;
        assert_eq!(
            converted["components"]["securitySchemes"],
            json!({
                "basic": {"type": "http", "scheme": "basic", "description": "d"},
                "header": {"type": "apiKey", "name": "X-Key", "in": "header"},
                "implicit": {"type": "oauth2", "flows": {"implicit": {"authorizationUrl": "https://a", "scopes": {}}}},
                "password": {"type": "oauth2", "flows": {"password": {"tokenUrl": "https://t", "scopes": {}}}},
                "application": {"type": "oauth2", "flows": {"clientCredentials": {"tokenUrl": "https://t", "scopes": {}}}},
                "code": {"type": "oauth2", "flows": {"authorizationCode": {
                    "authorizationUrl": "https://a", "tokenUrl": "https://t", "scopes": {"read": "r"},
                }}},
                // The token is still sent; where to get one and what it may carry are unknown.
                "unknown-flow": {"type": "oauth2", "flow": "device", "scopes": {}, "flows": {}},
            })
        );
        // OpenAPI 3 has no scheme for these, so they stay where they were.
        assert_eq!(
            converted["securityDefinitions"],
            json!({
                "cookie": {"type": "apiKey", "name": "key", "in": "cookie"},
                "unknown-type": {"type": "openIdConnect"},
            })
        );
        assert_eq!(
            found(&diagnostics),
            [
                "degrade: malformed-member at /securityDefinitions/cookie",
                "degrade: malformed-member at /components/securitySchemes/unknown-flow/flow",
                "degrade: malformed-member at /securityDefinitions/unknown-type",
            ]
        );
    }

    #[test_util::test]
    fn a_collection_format_openapi_3_cannot_spell_costs_the_parameter_or_its_operation() {
        let tabs = |required: bool| {
            json!({"name": "tabs", "in": "query", "required": required, "type": "array",
                   "items": {"type": "string"}, "collectionFormat": "tsv"})
        };
        let document = with_paths(&json!({
            "/search": {"get": {
                "operationId": "search",
                "parameters": [tabs(false), {"name": "q", "in": "query", "type": "string"}],
                "responses": {"204": {"description": "done"}},
            }},
            "/strict": {"get": {
                "operationId": "strictSearch",
                "parameters": [tabs(true)],
                "responses": {"204": {"description": "done"}},
            }},
        }));
        let output = generate(&serde_json::to_vec(&document)?, &Config::default())?;
        let client = &output.files[Utf8Path::new("src/client.rs")];
        // The optional parameter is not sent, and the operation it is required by is not
        // generated at all.
        let params = declaration(client, "pub struct SearchParams")?;
        assert!(
            params.contains("pub q:") && !params.contains("tabs"),
            "{params}"
        );
        assert!(!client.contains("strict_search"), "{client}");
        assert_eq!(
            found(&output.diagnostics),
            [
                "degrade: query-serialization-style at /paths/~1search/get/parameters/tabs",
                "degrade: query-serialization-style at /paths/~1strict/get/parameters/tabs",
            ]
        );
    }

    #[test_util::test]
    fn an_optional_field_one_form_cannot_encode_is_left_out_of_that_form_only() {
        let document = with_paths(&json!({"/notes": {"post": {
            "operationId": "addNote",
            "consumes": ["multipart/form-data", "application/x-www-form-urlencoded"],
            "parameters": [
                {"name": "text", "in": "formData", "required": true, "type": "string"},
                {"name": "tags", "in": "formData", "type": "array", "items": {"type": "string"}},
            ],
            "responses": {"204": {"description": "done"}},
        }}}));
        let output = generate(&serde_json::to_vec(&document)?, &Config::default())?;
        let types = &output.files[Utf8Path::new("src/types.rs")];
        let multipart = declaration(types, "pub struct AddNoteBodyFormData")?;
        let urlencoded = declaration(types, "pub struct AddNoteBodyXWwwFormUrlencoded")?;
        assert!(!multipart.contains("tags"), "{multipart}");
        assert!(urlencoded.contains("pub tags:"), "{urlencoded}");
    }

    #[test_util::test]
    fn a_response_with_no_media_type_is_read_as_its_schema_fits() {
        let document = with_paths(&json!({
            "/thing": {"get": {
                "operationId": "getThing",
                "responses": {"200": {"description": "ok", "schema": {"type": "object", "properties": {"id": {"type": "integer"}}}}},
            }},
            "/blob": {"get": {
                "operationId": "getBlob",
                "responses": {"200": {"description": "ok", "schema": {"type": "file"}}},
            }},
        }));
        let output = generate(&serde_json::to_vec(&document)?, &Config::default())?;
        let client = &output.files[Utf8Path::new("src/client.rs")];
        let thing = declaration(client, "impl<'a> GetThingRequest<'a>")?;
        let blob = declaration(client, "impl<'a> GetBlobRequest<'a>")?;
        assert!(thing.contains("support::decode_lenient"), "{thing}");
        assert!(blob.contains("support::decode_bytes"), "{blob}");
        assert_eq!(
            found(&output.diagnostics),
            [
                "degrade: undeclared-media-type at /paths/~1blob/get/responses/200/content",
                "degrade: undeclared-media-type at /paths/~1thing/get/responses/200/content",
            ]
        );
    }

    /// What the edge case says it costs, read off the generated types.
    #[test_util::test]
    fn a_discriminator_base_is_never_a_variant_of_its_own() {
        let mut document = with_paths(&json!({
            "/pets": {"get": {"operationId": "getPet", "produces": ["application/json"],
                "responses": {"200": {"description": "ok", "schema": {"$ref": "#/definitions/Pet"}}}}},
            "/shapes": {"get": {"operationId": "getShape", "produces": ["application/json"],
                "responses": {"200": {"description": "ok", "schema": {"$ref": "#/definitions/Shape"}}}}},
        }));
        let base = json!({"type": "object", "discriminator": "kind", "required": ["kind"],
                          "properties": {"kind": {"type": "string"}}});
        let extending = |parent: &str, member: &str| {
            json!({"allOf": [{"$ref": format!("#/definitions/{parent}")},
                             {"type": "object", "properties": {member: {"type": "integer"}}}]})
        };
        document["definitions"] = json!({
            "Pet": base,
            "Cat": extending("Pet", "lives"),
            "Dog": extending("Pet", "barks"),
            "Shape": base,
            "Circle": extending("Shape", "radius"),
        });
        let output = generate(&serde_json::to_vec(&document)?, &Config::default())?;
        let types = &output.files[Utf8Path::new("src/types.rs")];

        // Two descendants are the mapping's variants, and the base is not one of them.
        let pet = declaration(types, "pub enum Pet")?;
        assert!(
            pet.contains("Cat(") && pet.contains("Dog(") && !pet.contains("Pet("),
            "{pet}"
        );
        // One descendant makes no union, and the member it adds is part of no type generated
        // for the base.
        assert!(!types.contains("pub enum Shape"), "{types}");
        let shape = declaration(types, "pub struct Shape")?;
        assert!(!shape.contains("radius"), "{shape}");

        let edges: Vec<&str> = output
            .diagnostics
            .iter()
            .filter(|found| found.class() == BreakageClass::DiscriminatorEdgeCase)
            .map(Diagnostic::detail)
            .collect();
        assert_eq!(edges.len(), 2, "{edges:?}");
        assert!(
            edges
                .iter()
                .any(|detail| detail.contains("not one of the mapping's variants")),
            "{edges:?}"
        );
        assert!(
            edges.iter().any(|detail| detail.contains("no union")),
            "{edges:?}"
        );
    }

    /// What the edge case says a base composing `allOf` costs, read off the generated types.
    #[test_util::test]
    fn a_discriminator_base_composing_all_of_dispatches_nothing() {
        let mut document = with_paths(&json!({
            "/pets": {"get": {"operationId": "getPet", "produces": ["application/json"],
                "responses": {"200": {"description": "ok", "schema": {"$ref": "#/definitions/Pet"}}}}},
        }));
        let extending = |member: &str| {
            json!({"allOf": [{"$ref": "#/definitions/Pet"},
                             {"type": "object", "properties": {member: {"type": "integer"}}}]})
        };
        document["definitions"] = json!({
            "Common": {"type": "object", "properties": {"id": {"type": "integer"}}},
            "Pet": {"discriminator": "kind", "required": ["kind"], "allOf": [
                {"$ref": "#/definitions/Common"},
                {"type": "object", "properties": {"kind": {"type": "string"}}},
            ]},
            "Cat": extending("lives"),
            "Dog": extending("barks"),
        });
        let output = generate(&serde_json::to_vec(&document)?, &Config::default())?;
        let types = &output.files[Utf8Path::new("src/types.rs")];

        // `Pet` is a struct, so a `Cat` or `Dog` payload is read as one, with the members its
        // definition adds kept beside the declared ones rather than read as its own type.
        assert!(!types.contains("pub enum Pet"), "{types}");
        let pet = declaration(types, "pub struct Pet")?;
        assert!(
            !pet.contains("lives") && !pet.contains("barks") && pet.contains("extra"),
            "{pet}"
        );
        // Each descendant is still a type of its own where the description names it.
        let cat = declaration(types, "pub struct Cat")?;
        let dog = declaration(types, "pub struct Dog")?;
        assert!(cat.contains("lives"), "{cat}");
        assert!(dog.contains("barks"), "{dog}");

        let edges: Vec<&str> = output
            .diagnostics
            .iter()
            .filter(|found| found.class() == BreakageClass::DiscriminatorEdgeCase)
            .map(Diagnostic::detail)
            .collect();
        let [edge] = edges.as_slice() else {
            eyre::bail!("one discriminator edge case, not {edges:?}");
        };
        assert!(
            edge.contains("no dispatch over them is generated"),
            "{edge}"
        );
    }

    #[test_util::test]
    fn a_media_type_choice_names_the_converted_content_position() {
        let document = with_paths(&json!({"/pets": {"post": {
            "operationId": "createPet",
            "consumes": ["application/json", "application/merge-patch+json"],
            "parameters": [{"name": "pet", "in": "body", "schema": {"type": "object"}}],
            "responses": {"204": {"description": "done"}},
        }}}));
        let config = Config {
            media_types: [(
                "/paths/~1pets/post/requestBody/content".to_owned(),
                "application/merge-patch+json".to_owned(),
            )]
            .into_iter()
            .collect(),
            ..Config::default()
        };
        let output = generate(&serde_json::to_vec(&document)?, &config)?;
        let choice = output
            .diagnostics
            .iter()
            .find(|found| found.class() == BreakageClass::MultiMediaType)
            .ok_or_eyre("the body declares two media types")?;
        assert!(
            choice
                .detail()
                .contains("accepts only `application/merge-patch+json`"),
            "{choice}"
        );
    }

    #[test_util::test]
    fn an_acceptance_names_one_copy_of_a_top_level_response() {
        let mut document = with_paths(&json!({
            "/a": {"get": {"responses": {"410": {"$ref": "#/responses/Gone"}}}},
            "/b": {"get": {"responses": {"410": {"$ref": "#/responses/Gone"}}}},
        }));
        document["responses"] = json!({"Gone": {
            "description": "gone",
            "examples": {"application/json": {"message": "gone"}},
        }});
        let at = JsonPointer::root()
            .child("paths")
            .child("/a")
            .child("get")
            .child("responses")
            .child("410");
        let config = Config {
            deny: Deny {
                accept: vec![Accept {
                    class: BreakageClass::InvalidExample,
                    action: Action::Warn,
                    at: at.clone(),
                    reason: None,
                }],
                ..Deny::default()
            },
            ..Config::default()
        };
        let output = generate(&serde_json::to_vec(&document)?, &config)?;
        let accepted = |location: &str| {
            output
                .diagnostics
                .iter()
                .find(|found| {
                    found.class() == BreakageClass::InvalidExample
                        && found.location().to_string() == location
                })
                .map(Diagnostic::accepted)
        };
        assert_eq!(accepted("/paths/~1a/get/responses/410"), Some(true));
        assert_eq!(accepted("/paths/~1b/get/responses/410"), Some(false));
        assert_eq!(output.unmatched_accepts, []);
    }
}
