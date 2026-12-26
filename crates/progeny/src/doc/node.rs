//! The nodes a Reference Object can stand for, found by their position in the document.

use std::collections::BTreeMap;

use super::{
    Callback, Components, Document, Example, Header, Link, MaybeRef, MediaType, Operation,
    Parameter, PathItem, RequestBody, Response, SecurityScheme,
};
use crate::diag::JsonPointer;

/// A node of one of the types a Reference Object can stand for.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Node<'a> {
    Response(&'a MaybeRef<Response>),
    Parameter(&'a MaybeRef<Parameter>),
    Header(&'a MaybeRef<Header>),
    RequestBody(&'a MaybeRef<RequestBody>),
    Example(&'a MaybeRef<Example>),
    Link(&'a MaybeRef<Link>),
    Callback(&'a MaybeRef<Callback>),
    PathItem(&'a MaybeRef<PathItem>),
    SecurityScheme(&'a MaybeRef<SecurityScheme>),
}

/// A type a Reference Object can stand for.
pub(crate) trait Referable: Sized {
    /// What OpenAPI calls it, for a sentence.
    const NAME: &'static str;

    /// The node as one of this type, or `None` for one of another type.
    fn of(node: Node<'_>) -> Option<&MaybeRef<Self>>;
}

macro_rules! referable {
    ($($ty:ident $name:literal),* $(,)?) => {$(
        impl Referable for $ty {
            const NAME: &'static str = $name;

            fn of(node: Node<'_>) -> Option<&MaybeRef<Self>> {
                match node {
                    Node::$ty(node) => Some(node),
                    _ => None,
                }
            }
        }
    )*};
}

referable! {
    Response "response",
    Parameter "parameter",
    Header "header",
    RequestBody "request body",
    Example "example",
    Link "link",
    Callback "callback",
    PathItem "path item",
    SecurityScheme "security scheme",
}

impl Document {
    /// The node at `pointer`, where one of the referable types sits.
    ///
    /// Any position counts, and not only one under `components`: a bundler writes a shared node
    /// where it is first used, and references that place from the others.
    pub(crate) fn node(&self, pointer: &JsonPointer) -> Option<Node<'_>> {
        let path: Vec<&str> = pointer.tokens().iter().map(String::as_str).collect();
        let (mut node, mut rest) = match path.as_slice() {
            ["paths", route, rest @ ..] => (
                Node::PathItem(self.paths.as_ref()?.items.get(*route)?),
                rest,
            ),
            ["webhooks", name, rest @ ..] => {
                (Node::PathItem(entry(self.webhooks.as_ref(), name)?), rest)
            }
            ["components", section, name, rest @ ..] => {
                (self.components.as_ref()?.node(section, name)?, rest)
            }
            _ => return None,
        };
        while !rest.is_empty() {
            (node, rest) = node.within(rest)?;
        }
        Some(node)
    }
}

impl Components {
    fn node(&self, section: &str, name: &str) -> Option<Node<'_>> {
        Some(match section {
            "responses" => Node::Response(entry(self.responses.as_ref(), name)?),
            "parameters" => Node::Parameter(entry(self.parameters.as_ref(), name)?),
            "headers" => Node::Header(entry(self.headers.as_ref(), name)?),
            "requestBodies" => Node::RequestBody(entry(self.request_bodies.as_ref(), name)?),
            "examples" => Node::Example(entry(self.examples.as_ref(), name)?),
            "links" => Node::Link(entry(self.links.as_ref(), name)?),
            "callbacks" => Node::Callback(entry(self.callbacks.as_ref(), name)?),
            "pathItems" => Node::PathItem(entry(self.path_items.as_ref(), name)?),
            "securitySchemes" => Node::SecurityScheme(entry(self.security_schemes.as_ref(), name)?),
            _ => return None,
        })
    }
}

impl<'a> Node<'a> {
    /// The next referable node on `path` below this one, and what is left of the path there.
    fn within<'p>(self, path: &'p [&'p str]) -> Option<(Node<'a>, &'p [&'p str])> {
        match (self, path) {
            (Node::PathItem(MaybeRef::Item(item)), ["parameters", index, rest @ ..]) => {
                Some((parameter(item.parameters.as_deref(), index)?, rest))
            }
            (Node::PathItem(MaybeRef::Item(item)), [method, rest @ ..]) => {
                let mut operations = item.operations();
                let (_, operation) = operations.find(|(it, _)| it.slug() == *method)?;
                in_operation(operation, rest)
            }
            (Node::Callback(MaybeRef::Item(callback)), [expression, rest @ ..]) => {
                Some((Node::PathItem(callback.expressions.get(*expression)?), rest))
            }
            (Node::Response(MaybeRef::Item(response)), ["headers", name, rest @ ..]) => {
                Some((Node::Header(entry(response.headers.as_ref(), name)?), rest))
            }
            (Node::Response(MaybeRef::Item(response)), ["links", name, rest @ ..]) => {
                Some((Node::Link(entry(response.links.as_ref(), name)?), rest))
            }
            (Node::Response(MaybeRef::Item(response)), ["content", rest @ ..]) => {
                in_content(response.content.as_ref(), rest)
            }
            (Node::RequestBody(MaybeRef::Item(body)), ["content", rest @ ..]) => {
                in_content(body.content.as_ref(), rest)
            }
            (Node::Parameter(MaybeRef::Item(parameter)), ["examples", name, rest @ ..]) => Some((
                Node::Example(entry(parameter.examples.as_ref(), name)?),
                rest,
            )),
            (Node::Parameter(MaybeRef::Item(parameter)), ["content", rest @ ..]) => {
                in_content(parameter.content.as_ref(), rest)
            }
            (Node::Header(MaybeRef::Item(header)), ["examples", name, rest @ ..]) => {
                Some((Node::Example(entry(header.examples.as_ref(), name)?), rest))
            }
            (Node::Header(MaybeRef::Item(header)), ["content", rest @ ..]) => {
                in_content(header.content.as_ref(), rest)
            }
            _ => None,
        }
    }
}

fn in_operation<'a, 'p>(
    operation: &'a Operation,
    path: &'p [&'p str],
) -> Option<(Node<'a>, &'p [&'p str])> {
    match path {
        ["parameters", index, rest @ ..] => {
            Some((parameter(operation.parameters.as_deref(), index)?, rest))
        }
        ["requestBody", rest @ ..] => {
            Some((Node::RequestBody(operation.request_body.as_ref()?), rest))
        }
        ["responses", status, rest @ ..] => {
            let responses = operation.responses.as_ref()?;
            let response = match *status {
                "default" => responses.default.as_ref(),
                status => responses.statuses.get(status),
            };
            Some((Node::Response(response?), rest))
        }
        ["callbacks", name, rest @ ..] => Some((
            Node::Callback(entry(operation.callbacks.as_ref(), name)?),
            rest,
        )),
        _ => None,
    }
}

fn in_content<'a, 'p>(
    content: Option<&'a BTreeMap<String, MediaType>>,
    path: &'p [&'p str],
) -> Option<(Node<'a>, &'p [&'p str])> {
    let (media_type, path) = path.split_first()?;
    let media_type = content?.get(*media_type)?;
    match path {
        ["examples", name, rest @ ..] => Some((
            Node::Example(entry(media_type.examples.as_ref(), name)?),
            rest,
        )),
        ["encoding", member, "headers", name, rest @ ..] => {
            let encoding = media_type.encoding.as_ref()?.get(*member)?;
            Some((Node::Header(entry(encoding.headers.as_ref(), name)?), rest))
        }
        _ => None,
    }
}

fn parameter<'a>(parameters: Option<&'a [MaybeRef<Parameter>]>, index: &str) -> Option<Node<'a>> {
    let position: usize = index.parse().ok()?;
    // RFC 6901 knows one spelling of an index.
    let parameter = parameters?.get(position)?;
    (position.to_string() == index).then_some(Node::Parameter(parameter))
}

fn entry<'a, T>(section: Option<&'a BTreeMap<String, T>>, name: &str) -> Option<&'a T> {
    section?.get(name)
}
