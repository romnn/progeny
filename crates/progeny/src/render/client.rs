//! The calling side: one `Client`, one params struct and one request per operation.
//!
//! Everything here is transcription. Which media type a body uses, how a parameter serializes,
//! which status arms exist and in what order — all of it was decided in [`crate::api`] and is
//! sitting in a record; this turns records into tokens and makes no choice of its own.
//!
//! Two shapes are worth knowing before reading the output.
//!
//! **Parameters are a struct, checked by construction.** An operation that takes input gets a
//! `FooParams` struct — a required input is a plain field, an optional one an `Option`, and the
//! struct literal is the only constructor — so a missing required input, or one the description
//! adds later, is a missing-field compile error at every call site rather than anything at
//! runtime. The `FooRequest` the accessor returns binds those params to the client and carries
//! only what the description does not declare — an extra header — and `send`.
//!
//! **A per-operation response type is emitted only when the document needs one.** One success arm
//! yields that arm's type directly; several yield an enum. The same for errors. An operation with
//! one `200` and one `404` therefore adds no types at all, which is the overwhelmingly common case
//! and the reason the client does not double the size of a generated crate.
//! An arm that declares a header with a typed field yields a payload of its own instead, its body
//! beside a group of the typed headers, so the two are read from one arm and handed back as one.

use std::collections::BTreeSet;

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::api::{
    ApiModel, BodyContract, CredentialScheme, FormSpec, HeaderTypes, Location, OperationContract,
    PaginationContract, ParamContract, PartKind, PartSpec, Piece, Place, ResponseArm, ResponseBody,
    ResponseHeader, Style, Wrap, type_suffix,
};
use crate::config::{BytesRepr, Config};
use crate::contract::{Contracts, RustIdent, TypeRef};
use crate::support::Decoding;

use super::types::{
    Scope, docs as docs_of, docs_prose, one_line, response_body_is_boxed, response_enum_type_path,
    response_type_path, type_path as type_tokens, type_ref_in,
};

/// Render the client module.
pub(super) fn render(
    model: &ApiModel,
    contracts: &Contracts,
    config: &Config,
    decoding: Decoding,
) -> TokenStream {
    let base = default_base_url(model);
    let methods = model.operations().iter().map(|operation| {
        let name = ident(&operation.rust_name);
        let request = request_name(operation);
        let docs = docs_of(&operation.docs, config.docs);
        // A deprecated operation's request and params are `#[deprecated]`, and this accessor names
        // both — uses rustc lints, in the consumer's crate, about code the consumer did not
        // write. The method carrying `#[deprecated]` itself exempts neither: being deprecated is
        // not a licence to name deprecated things. The request's own `impl` carries the same
        // expectation for the same reason.
        let deprecation = operation.docs.deprecated.then(|| {
            quote! {
                #[expect(
                    deprecated,
                    reason = "the generated accessor deliberately returns a deprecated operation"
                )]
            }
        });
        let arm = if takes_params(operation) {
            let params = params_name(operation);
            quote! {
                pub fn #name(&self, params: #params) -> #request<'_> {
                    #request::new(self, params)
                }
            }
        } else {
            quote! {
                pub fn #name(&self) -> #request<'_> {
                    #request::new(self)
                }
            }
        };
        quote! {
            #docs
            #deprecation
            #[must_use]
            #arm
        }
    });

    // A body variant is its primary's operation under another media type and gets no `Operation`
    // variant of its own, so it observes under the primary's name — which is the operation the
    // description declares. The primaries come first in model order, each followed by its
    // variants.
    let mut primary: Option<proc_macro2::Ident> = None;
    let named: Vec<(&OperationContract, proc_macro2::Ident)> = model
        .operations()
        .iter()
        .map(|operation| {
            let variant = super::operations::variant(operation);
            if operation.body_variant {
                let named = primary.clone().unwrap_or(variant);
                (operation, named)
            } else {
                primary = Some(variant.clone());
                (operation, variant)
            }
        })
        .collect();
    let interfaces = named
        .iter()
        .map(|(operation, variant)| interface(operation, variant, contracts, config, decoding));

    let http_methods = super::operations::METHODS.map(|(variant, token)| {
        let variant = format_ident!("{variant}");
        let constant = format_ident!("{token}");
        quote! { operations::Method::#variant => ::reqwest::Method::#constant, }
    });

    let client = client_struct(methods, model.schemes(), decoding, config.docs);
    let observing = observing(decoding);
    let reading = reading_docs(model, decoding);
    quote! {
        //! The calling side.
        #reading

        use super::operations;
        use super::support;

        #[doc(inline)]
        pub use super::support::{
            BodyReadError, BodyTooLarge, DecodeError, Degradations, Error, HeaderDecodeError,
            HeaderProblem, ResponseValue,
        };

        #observing

        #client

        #base

        /// The `reqwest` method for a declared one, for a caller that builds its own request or
        /// keys middleware by operation.
        ///
        /// A free function rather than a `From` impl: under Workspace packaging both types are
        /// foreign to this crate, and the impl would be an orphan-rule error. `reqwest::Method`
        /// is `http::Method`, so this and the server's `http_method` yield one type.
        #[must_use]
        pub fn http_method(method: operations::Method) -> ::reqwest::Method {
            match method {
                #(#http_methods)*
            }
        }

        #(#interfaces)*
    }
}

/// The module's paragraph on how responses are read, under the decoding it is rendered with.
fn reading_docs(model: &ApiModel, decoding: Decoding) -> TokenStream {
    let typed_headers = model.operations().iter().any(|operation| {
        operation
            .responses
            .arms
            .iter()
            .chain(&operation.responses.default)
            .any(|arm| !arm.headers.is_empty())
    });
    if decoding.is_lenient() {
        let headers = typed_headers.then(|| {
            quote! {
                //! A header a response declares is read the same way, into its typed field: one
                //! that is absent or unreadable is `None`, and reported beside the body's drift.
            }
        });
        quote! {
            //!
            //! A response body is read leniently, into its *read form* (`types::read`): a
            //! member that is absent, `null` or unreadable is `None`, an element that cannot be
            //! read is left out, and an undeclared member is kept. None of it is silent — the
            //! [`ResponseValue`] carries a [`Degradations`] report of everything tolerated, and
            //! [`Client::observe`] hands every degraded response to one function for an
            //! application that wants to see drift in one place.
            #headers
        }
    } else {
        let headers = typed_headers.then(|| {
            quote! {
                //! A header a response declares matches its declaration in the same way, or the
                //! response fails with [`Error::HeaderDecode`].
            }
        });
        quote! {
            //!
            //! A response body is read strictly: once it has arrived whole, it matches the
            //! description or the response fails with [`Error::Decode`].
            #headers
        }
    }
}

/// The observer hook's two types, rendered here rather than shipped with the runtime.
///
/// `Degraded` names the operation as an `operations::Operation`, which is a type this document
/// generated — so the verbatim runtime, which knows nothing about any one description, cannot
/// declare either of these. `Observer` is the client's own business: only `Client::observe` makes
/// one and only `observed` calls it, so it is not part of what the module exports.
///
/// A strict client has `Degraded` alone, because nothing it decodes is ever degraded: see
/// [`observer_hook`].
fn observing(decoding: Decoding) -> TokenStream {
    let degraded = quote! {
        /// A response the decoder tolerated something in, as handed to a client's observer.
        ///
        /// Borrowed, because the observer sees every degraded response and most observers count
        /// or log; one that keeps a report clones it.
        #[derive(Debug, Clone, Copy)]
        pub struct Degraded<'a> {
            /// The operation the response answered.
            pub operation: operations::Operation,
            /// The status the server answered with.
            pub status: ::reqwest::StatusCode,
            /// What the decoder tolerated.
            pub degradations: &'a Degradations,
        }
    };
    if !decoding.is_lenient() {
        return degraded;
    }
    quote! {
        #degraded

        /// A hook a client calls with every degraded response, before handing the response back.
        ///
        /// The one way to see drift across a whole application without threading each response's
        /// report through every call site: counting into a metric, logging at a level the
        /// application chooses, or failing a test. It sees the same report the response carries
        /// and can change nothing about it. `Send + Sync` so a client holding one can be shared
        /// across tasks.
        #[derive(Clone)]
        struct Observer(
            ::std::sync::Arc<dyn Fn(Degraded<'_>) + ::std::marker::Send + ::std::marker::Sync>,
        );

        impl Observer {
            /// Wrap a function as an observer.
            fn new(
                observe: impl Fn(Degraded<'_>)
                + ::std::marker::Send
                + ::std::marker::Sync
                + 'static,
            ) -> Self {
                Self(::std::sync::Arc::new(observe))
            }

            /// Hand one degraded response to the function.
            fn notify(&self, degraded: Degraded<'_>) {
                (self.0)(degraded);
            }
        }

        impl ::std::fmt::Debug for Observer {
            fn fmt(
                &self,
                formatter: &mut ::std::fmt::Formatter<'_>,
            ) -> ::std::fmt::Result {
                formatter.write_str("Observer")
            }
        }
    }
}

/// What the client holds for its observer, how `observe` stores one, and how a response is shown
/// to it.
struct ObserverHook {
    field: TokenStream,
    init: TokenStream,
    observe: TokenStream,
    observed: TokenStream,
}

/// The observer hook under the client's decoding.
///
/// A strict decode tolerates nothing, so no response is ever degraded and nothing would call the
/// hook. The client still takes an observer, because its shape is the same under both decodings
/// and a consumer moves between them without an API fork, but it holds none and shows nothing.
/// Code no response reaches is not rendered at all: whether rustc calls it dead depends on the
/// toolchain, since some treat an item expected dead as a root that keeps what it calls alive.
fn observer_hook(decoding: Decoding) -> ObserverHook {
    if !decoding.is_lenient() {
        return ObserverHook {
            field: TokenStream::new(),
            init: TokenStream::new(),
            observe: quote! {
                ///
                /// This one drops `observe` at once, and anything it captured with it.
                #[must_use]
                pub fn observe(
                    self,
                    _observe: impl Fn(Degraded<'_>) + ::std::marker::Send + ::std::marker::Sync + 'static,
                ) -> Self {
                    self
                }
            },
            observed: TokenStream::new(),
        };
    }
    ObserverHook {
        field: quote! { observer: ::std::option::Option<Observer>, },
        init: quote! { observer: ::std::option::Option::None, },
        observe: quote! {
            #[must_use]
            pub fn observe(
                mut self,
                observe: impl Fn(Degraded<'_>) + ::std::marker::Send + ::std::marker::Sync + 'static,
            ) -> Self {
                self.observer = ::std::option::Option::Some(Observer::new(observe));
                self
            }
        },
        observed: quote! {
            /// A response on its way back to the caller, shown to the observer if degraded.
            ///
            /// No method, because an operation of the name would define it a second time.
            fn observed<T>(
                client: &Client,
                operation: operations::Operation,
                response: ResponseValue<T>,
            ) -> ResponseValue<T> {
                if let ::std::option::Option::Some(observer) = &client.observer
                    && response.is_degraded()
                {
                    observer.notify(Degraded {
                        operation,
                        status: response.status(),
                        degradations: response.degradations(),
                    });
                }
                response
            }
        },
    }
}

/// The `Client` itself: its constructors, its accessors, the observer hook, and one accessor
/// per operation.
fn client_struct(
    methods: impl Iterator<Item = TokenStream>,
    schemes: &[CredentialScheme],
    decoding: Decoding,
    docs: crate::config::Docs,
) -> TokenStream {
    let ObserverHook {
        field: observer_field,
        init: observer_init,
        observe,
        observed,
    } = observer_hook(decoding);
    let held = credentials(schemes, docs);
    let credential_field = held.as_ref().map(|held| &held.field);
    let credential_init = held.as_ref().map(|held| &held.init);
    let credential_setters = held.as_ref().map(|held| &held.setters);
    quote! {
        /// A client for this API.
        ///
        /// Authentication and middleware are the host application's business: hand in a
        /// `reqwest::Client` configured however the service needs, and every request goes through
        /// it. progeny generates no hook system, because a preconfigured client already is one.
        ///
        /// The one hook it does have is [`Client::observe`]: a function called with every
        /// response the decoder tolerated something in, for an application that wants to see
        /// drift in one place rather than at every call site.
        #[derive(Debug, Clone)]
        pub struct Client {
            base_url: ::std::string::String,
            inner: ::reqwest::Client,
            #observer_field
            reading: support::BodyReading,
            #credential_field
        }

        impl Client {
            /// A client against `base_url`, with a default `reqwest::Client`.
            #[must_use]
            pub fn new(base_url: impl ::std::convert::Into<::std::string::String>) -> Self {
                Self::with_client(base_url, ::reqwest::Client::new())
            }

            /// A client against `base_url`, using a `reqwest::Client` the caller configured.
            #[must_use]
            pub fn with_client(
                base_url: impl ::std::convert::Into<::std::string::String>,
                inner: ::reqwest::Client,
            ) -> Self {
                let mut base_url = base_url.into();
                // Joining is `format!("{base}{path}")` and every path starts with `/`, so a
                // trailing slash here would produce a double one on every request.
                while base_url.ends_with('/') {
                    base_url.pop();
                }
                Self {
                    base_url,
                    inner,
                    #observer_init
                    reading: support::BodyReading::default(),
                    #credential_init
                }
            }

            /// The same client, calling `observe` with every response the decoder tolerated
            /// something in.
            ///
            /// Called once the body and the headers the response declares were decoded, and
            /// before the response is handed back, with the operation, the status and the same
            /// report the response carries. Nothing is logged or counted unless the application
            /// does it here. A crate generated with strict decoding tolerates nothing, so its
            /// observer is never called.
            #observe

            /// The same client, refusing any response body longer than `bytes` with
            /// [`Error::BodyTooLarge`].
            ///
            /// Takes a byte count, or `None` for **no limit** — not for "unset", which is what
            /// not calling this is.
            /// Here the two read the same: a client without a limit reads every body whole.
            /// The limit counts the body as the transport hands it over, after any content
            /// decoding, and is held while reading rather than trusted to `Content-Length`.
            ///
            /// A request's own `response_body_limit` overrides it, and a request's `None` lifts
            /// it for that request; a request that does not call it inherits this one.
            #[must_use]
            pub fn response_body_limit(mut self, bytes: impl Into<Option<usize>>) -> Self {
                self.reading = self.reading.limited(bytes.into());
                self
            }

            #credential_setters

            /// The base URL every request is built against.
            #[must_use]
            pub fn base_url(&self) -> &str {
                &self.base_url
            }

            /// The underlying HTTP client.
            #[must_use]
            pub fn client(&self) -> &::reqwest::Client {
                &self.inner
            }

            #(#methods)*
        }

        #observed
    }
}

/// What a client holding credentials adds to its struct: the field, its initializer and one setter
/// per scheme.
struct Holding {
    field: TokenStream,
    init: TokenStream,
    setters: TokenStream,
}

/// The held credentials, when the description has a scheme progeny sends.
///
/// One setter per scheme and nothing per operation beyond the static list of alternatives its
/// request passes: the choosing and the placing are the shipped `support::Credentials`'s.
fn credentials(schemes: &[CredentialScheme], docs: crate::config::Docs) -> Option<Holding> {
    if schemes.is_empty() {
        return None;
    }
    let places = schemes.iter().map(|scheme| match &scheme.place {
        Place::Header(name) => quote! { support::Place::Header(#name) },
        Place::Query(name) => quote! { support::Place::Query(#name) },
        Place::Cookie(name) => quote! { support::Place::Cookie(#name) },
        Place::Bearer | Place::Basic => quote! { support::Place::Authorization },
    });
    let setters = schemes
        .iter()
        .enumerate()
        .map(|(index, scheme)| setter(index, scheme, docs));
    Some(Holding {
        field: quote! { credentials: support::Credentials, },
        init: quote! { credentials: support::Credentials::new(&[#(#places),*]), },
        setters: quote! { #(#setters)* },
    })
}

/// The client setter for one scheme's credential, whose parameters follow where it goes.
///
/// A header-borne credential takes a `HeaderValue`, so a value that cannot be a header fails
/// where the caller builds it rather than at send time; a query or cookie key takes text, which
/// the client encodes; a username and password take text, which base64 makes a valid header.
fn setter(index: usize, scheme: &CredentialScheme, docs: crate::config::Docs) -> TokenStream {
    let setter = ident(&scheme.setter);
    let name = &scheme.name;
    let (summary, notes, signature, body) = match &scheme.place {
        Place::Header(header) => (
            format!(
                " The same client, holding `value` for the `{name}` scheme: the `{header}` header."
            ),
            Vec::new(),
            quote! { value: ::reqwest::header::HeaderValue },
            quote! { self.credentials.set(#index, value); },
        ),
        Place::Query(parameter) => (
            format!(
                " The same client, holding `value` for the `{name}` scheme: the `{parameter}` \
                 query parameter."
            ),
            vec![
                " A URL cannot be marked sensitive.".to_owned(),
                " No error the client returns names the URL itself (see [`Error`] for what \
                 else one can carry), but the URL with the key is still the request's: a \
                 `reqwest` middleware or a proxy can log it, and the response handed back with \
                 [`Error::UnexpectedStatus`] reports it from `url()`."
                    .to_owned(),
            ],
            quote! { value: impl Into<String> },
            quote! { self.credentials.set_text(#index, value.into()); },
        ),
        Place::Cookie(cookie) => (
            format!(
                " The same client, holding `value` for the `{name}` scheme: the `{cookie}` cookie."
            ),
            vec![
                " It joins the request's other cookies in one sensitive `Cookie` header, \
                 percent-encoded outside the characters a cookie value may hold."
                    .to_owned(),
            ],
            quote! { value: impl Into<String> },
            quote! { self.credentials.set_text(#index, value.into()); },
        ),
        Place::Bearer => (
            format!(
                " The same client, holding `token` for the `{name}` scheme: `Authorization: \
                 Bearer <token>`."
            ),
            token_notes(scheme),
            quote! { token: ::reqwest::header::HeaderValue },
            quote! { self.credentials.set_bearer(#index, &token); },
        ),
        Place::Basic => (
            format!(
                " The same client, holding `username` and `password` for the `{name}` scheme: \
                 `Authorization: Basic`."
            ),
            Vec::new(),
            quote! { username: &str, password: &str },
            quote! { self.credentials.set_basic(#index, username, password); },
        ),
    };
    // The blank line separates the description, so it goes when the description does.
    let description = scheme
        .description
        .as_ref()
        .filter(|_| docs == crate::config::Docs::Schema)
        .map(|description| {
            let prose = docs_prose(
                &crate::shape::Docs {
                    description: Some(description.clone()),
                    ..crate::shape::Docs::default()
                },
                docs,
            );
            quote! {
                #[doc = ""]
                #prose
            }
        });
    let summary = one_line(&summary);
    let notes = notes.iter().map(|note| {
        let note = one_line(note);
        quote! { #[doc = ""] #[doc = #note] }
    });
    quote! {
        #[doc = #summary]
        #description
        ///
        /// A request carries it when its operation requires the scheme, through the first
        /// alternative of the requirement this client holds every credential of; one it holds
        /// none for is sent without, for the server to answer.
        /// It is marked sensitive where it travels in a header, and whatever the request
        /// already carries under the same name wins over it.
        #(#notes)*
        #[must_use]
        pub fn #setter(mut self, #signature) -> Self {
            #body
            self
        }
    }
}

/// What a token setter says beyond the summary: that obtaining and refreshing a token is the
/// caller's, and which scopes an `oauth2` scheme declares.
fn token_notes(scheme: &CredentialScheme) -> Vec<String> {
    let mut notes = Vec::new();
    if scheme.kind == "oauth2" || scheme.kind == "openIdConnect" {
        notes.push(
            " The client does not obtain or refresh the token: set a fresh one on a clone of \
             the client, which shares its connection pool."
                .to_owned(),
        );
    }
    if !scheme.scopes.is_empty() {
        let scopes = scheme
            .scopes
            .iter()
            .map(|scope| format!("`{scope}`"))
            .collect::<Vec<_>>()
            .join(", ");
        notes.push(format!(
            " The scheme declares the scopes {scopes}; which an operation needs is in the \
             description, and the client does not check that the token carries them."
        ));
    }
    notes
}

/// A `Default` impl, when the document declares a server to default to.
///
/// Which URLs are usable is the model's ruling ([`ApiModel::default_server_url`]); this only
/// spells the impl.
fn default_base_url(model: &ApiModel) -> TokenStream {
    let Some(url) = model.default_server_url() else {
        return TokenStream::new();
    };
    let docs = one_line(&format!(
        " The first server the description declares: `{url}`."
    ));
    quote! {
        impl ::std::default::Default for Client {
            #[doc = #docs]
            fn default() -> Self {
                Self::new(#url)
            }
        }
    }
}

/// One operation's params struct, its request, its response types, and its `send`.
fn interface(
    operation: &OperationContract,
    variant: &proc_macro2::Ident,
    contracts: &Contracts,
    config: &Config,
    decoding: Decoding,
) -> TokenStream {
    let request = request_name(operation);
    let docs = docs_of(&operation.docs, config.docs);
    let operation_name = operation.rust_name.as_str();

    let takes = takes_params(operation);
    let params = params_name(operation);
    let params_decl = takes.then(|| params_struct(operation, contracts, config));
    let params_field = takes.then(|| {
        // The params type is `#[deprecated]` when the operation is, and a field naming it lints
        // even inside a struct that is itself deprecated — `#[deprecated]` on the holder exempts
        // nothing. Scoped to the one field that must name the type.
        let exempt = operation.docs.deprecated.then(|| {
            quote! {
                #[expect(
                    deprecated,
                    reason = "the generated request deliberately exposes deprecated API"
                )]
            }
        });
        quote! {
            #exempt
            params: #params,
        }
    });
    let params_arg = takes.then(|| quote! { , params: #params });
    let params_init = takes.then(|| quote! { params, });

    let payloads = payloads(operation, contracts, config, decoding);
    let success = success_type(operation, contracts, config);
    let failure = error_type(operation, contracts, config);
    let reading = Reading {
        operation: operation_name,
        variant,
        config,
        decoding,
    };
    let send = send(operation, &success.name, &failure.name, &reading);
    let reading_setters = reading_setters();
    let stream = stream(operation, contracts, config, decoding);

    let success_decl = &success.declaration;
    let failure_decl = &failure.declaration;
    let struct_docs = one_line(&format!(
        " The prepared request for [`Client::{operation_name}`]: `{} {}`.",
        operation.method.wire(),
        operation.path
    ));
    let holds = if takes {
        format!(
            " Holds the client and the operation's [`{params}`]. Everything the description \
             declares lives on the params; what it does not — an extra header — is set here."
        )
    } else {
        " Holds the client. A header the description does not declare is set here.".to_owned()
    };
    // An `impl` uses its deprecated request when the operation is deprecated, but an `impl` cannot
    // itself be deprecated. The expectation says this is the implementation of that deprecated
    // thing, not a new call site. Deprecated schema types are handled at the exact fields and
    // methods that name them.
    let deprecation = operation.docs.deprecated.then(|| {
        quote! {
            #[expect(
                deprecated,
                reason = "the generated request deliberately exposes deprecated API"
            )]
        }
    });

    quote! {
        #payloads
        #success_decl
        #failure_decl

        #params_decl

        #docs
        #[doc = ""]
        #[doc = #struct_docs]
        #[doc = ""]
        #[doc = #holds]
        #[derive(Debug, Clone)]
        pub struct #request<'a> {
            client: &'a Client,
            #params_field
            headers: ::reqwest::header::HeaderMap,
            reading: support::BodyReading,
        }

        #deprecation
        impl<'a> #request<'a> {
            fn new(client: &'a Client #params_arg) -> Self {
                Self {
                    client,
                    #params_init
                    headers: ::reqwest::header::HeaderMap::new(),
                    reading: support::BodyReading::default(),
                }
            }

            /// Set a header the description does not declare.
            ///
            /// A header the operation declares is a field of the params and belongs there; one
            /// set here replaces everything the request assembled under the same name — a
            /// declared header, the cookies, the body's content type. Typed as reqwest's own
            /// name and value so an invalid header cannot exist to fail at send time.
            #[must_use]
            pub fn header(
                mut self,
                name: ::reqwest::header::HeaderName,
                value: ::reqwest::header::HeaderValue,
            ) -> Self {
                self.headers.append(name, value);
                self
            }

            #reading_setters

            #send
            #stream
        }
    }
}

/// The two settings every request has for reading its response body.
///
/// Each only hands a value to the shipped `support::BodyReading`, so the reading itself stays in
/// the shared decoders.
/// Their docs are one line and point at the full contract, which is written once on the client
/// and the response rather than once per operation.
/// The limit's parameter names `Into` and `Option` through the prelude rather than by full path,
/// which keeps the signature on one line: the client module declares neither name.
fn reading_setters() -> TokenStream {
    quote! {
        /// Overrides [`Client::response_body_limit`]; `None` means unlimited, not inherited.
        #[must_use]
        pub fn response_body_limit(mut self, bytes: impl Into<Option<usize>>) -> Self {
            self.reading = self.reading.limited(bytes.into());
            self
        }

        /// Keep the body's bytes as they arrived, as [`ResponseValue::raw_body`].
        #[must_use]
        pub fn keep_raw_body(mut self) -> Self {
            self.reading = self.reading.keeping();
            self
        }
    }
}

/// The params struct: every input the operation takes, as one caller-built literal.
///
/// A required input is a plain field and an optional one an `Option`; there is no constructor and
/// no `Default`, so the literal is the only way to build one and every call site names every
/// input. A parameter the description adds later is a missing-field compile error at each of them
/// rather than a request quietly sent without it.
fn params_struct(
    operation: &OperationContract,
    contracts: &Contracts,
    config: &Config,
) -> TokenStream {
    let name = params_name(operation);
    let operation_name = operation.rust_name.as_str();
    let docs = docs_of(&operation.docs, config.docs);
    let fields = operation.params.iter().map(|param| {
        let field = ident(&param.rust_name);
        let ty = type_tokens(&param.ty, contracts, config);
        let ty = if param.required {
            ty
        } else {
            quote! { ::std::option::Option<#ty> }
        };
        let docs = docs_prose(&param.docs, config.docs);
        let note = one_line(&requirement_note(param));
        // The blank line is load-bearing. This sentence is progeny's, appended after the vendor's
        // prose, and without a paragraph break markdown reads it as a continuation of whatever the
        // description ended inside — `okta` ends several in a list item, which made progeny's own
        // sentence a lazy continuation of it. The struct docs and a documented `default` already
        // separate themselves the same way.
        quote! {
            #docs
            #[doc = ""]
            #[doc = #note]
            pub #field: #ty,
        }
    });
    let body_field = operation.body.as_ref().map(|body| {
        let ty = body_type(body, contracts, config, Scope::Edge);
        let (ty, note) = if body.required() {
            (ty, " The request body. Required.")
        } else {
            (quote! { ::std::option::Option<#ty> }, " The request body.")
        };
        quote! {
            #[doc = #note]
            pub body: #ty,
        }
    });
    let struct_docs = one_line(&format!(
        " The parameters of [`Client::{operation_name}`]: `{} {}`.",
        operation.method.wire(),
        operation.path
    ));
    quote! {
        #docs
        #[doc = ""]
        #[doc = #struct_docs]
        #[doc = ""]
        #[doc = " Every input the operation takes: a required one as a plain field, an optional \
                 one as an `Option`. The struct literal is the only constructor, so a call site \
                 names them all — an input the description adds later is a compile error here \
                 rather than a request quietly sent without it."]
        #[derive(Debug, Clone)]
        pub struct #name {
            #(#fields)*
            #body_field
        }
    }
}

/// The provenance line under an input's own docs: where it travels, whether it must be set, and
/// whether the document deprecates it — in prose, because the field cannot carry
/// `#[deprecated]` without warning at every literal that is obliged to name it.
fn requirement_note(param: &ParamContract) -> String {
    let deprecated = if param.docs.deprecated {
        "Deprecated. "
    } else {
        ""
    };
    if param.required {
        format!(
            " {deprecated}Required. Sent as the `{}` {} parameter.",
            param.wire_name,
            param.style.location().slug()
        )
    } else {
        format!(
            " {deprecated}Sent as the `{}` {} parameter.",
            param.wire_name,
            param.style.location().slug()
        )
    }
}

/// The stream over every item of every page, for an operation whose pagination was declared.
///
/// Built on the request's own `send`, and on the request deriving `Clone`: each page is a fresh
/// request with one parameter changed, which is exactly what the declaration describes. Nothing
/// here is inferred — the cursor parameter, the member holding the next cursor and the member
/// holding the items were all named by the caller and checked against the document before this ran.
///
/// The plain `send` stays. A stream is an additional way to call the operation and never the only
/// one: a caller who wants one page asks for one page.
fn stream(
    operation: &OperationContract,
    contracts: &Contracts,
    config: &Config,
    decoding: Decoding,
) -> TokenStream {
    let Some(pagination) = &operation.pagination else {
        return TokenStream::new();
    };
    let item = type_tokens(&pagination.item, contracts, config);
    let failure = error_type(operation, contracts, config).name;
    let cursor = ident(&pagination.cursor_param);
    let value = pagination
        .cursor_wraps
        .iter()
        .rev()
        .fold(quote! { cursor }, |value, wrap| match wrap {
            Wrap::Option => quote! { ::std::option::Option::Some(#value) },
            Wrap::Presence => quote! { support::Presence::Value(#value) },
            Wrap::Box => quote! { ::std::boxed::Box::new(#value) },
        });
    let assign = quote! { page_request.params.#cursor = #value; };
    let mut params = operation.params_at(Location::Query);
    let sent = params
        .find(|param| param.rust_name == pagination.cursor_param)
        .filter(|_| pagination.cursor_vanishes)
        .map(|param| {
            let value = param_value(param);
            let pairs = query_pairs(param);
            quote! {
                // One that is written as no parameter would ask for the first page again.
                let next = next.filter(|value| {
                    let value = #value;
                    !#pairs.is_empty()
                });
            }
        });
    // A page whose arm types a header is its payload, and the walk starts at its body.
    let body = success_arms(operation)
        .first()
        .is_some_and(|arm| !arm.headers.is_empty())
        .then(|| quote! { .body });
    let page = page_walk(pagination, body.as_ref(), contracts, config, decoding);
    let docs = format!(
        " Every item of every page, following `{}` until the service stops sending one{}.",
        pagination.cursor_param,
        if pagination.cursor_vanishes {
            " or sends one that is written as no parameter"
        } else {
            ""
        }
    );
    let errors = if decoding.is_lenient() {
        quote! {
            ///
            /// # Errors
            ///
            /// The stream ends with the error of the page that failed: what [`Self::send`]
            /// returns for one page, and [`Error::DegradedPage`] when a page decoded but was
            /// degraded on the path to its items or its next cursor — an element of the items
            /// that could not be read, or the items or cursor member absent or unreadable.
            /// That error carries the page's status, headers and report with its body set
            /// aside. Drift inside an item does not end the stream. Items already yielded stay
            /// yielded; a caller who wants what such a page could still give reads it with
            /// `send` on the same request.
        }
    } else {
        quote! {
            ///
            /// # Errors
            ///
            /// The stream ends with the error of the page that failed: what [`Self::send`]
            /// returns for one page.
        }
    };

    quote! {
        #[doc = #docs]
        #errors
        pub fn stream(
            self,
        ) -> impl ::futures_core::Stream<
            Item = ::std::result::Result<#item, Error<#failure>>,
        > + 'a {
            // `try_unfold` carries the request forward as its state, so the borrow of the client
            // lives as long as the stream rather than as long as one page.
            let pages = ::futures_util::stream::try_unfold(
                ::std::option::Option::Some((self, ::std::option::Option::None)),
                |state| async move {
                    let ::std::option::Option::Some((request, cursor)) = state else {
                        // The error type is named here and nowhere else in the closure: this arm
                        // never fails, so nothing else in it tells the compiler what `E` is.
                        return ::std::result::Result::<_, Error<#failure>>::Ok(
                            ::std::option::Option::None,
                        );
                    };
                    let mut page_request = ::std::clone::Clone::clone(&request);
                    if let ::std::option::Option::Some(cursor) = cursor {
                        #assign
                    }
                    #page
                    #sent
                    // The end of the stream is the service declining to send a next cursor, which
                    // is the only signal the declaration gives and the only one this trusts. A page
                    // that came back empty is not the same statement and does not stop it.
                    let state = next.map(|next| (request, ::std::option::Option::Some(next)));
                    ::std::result::Result::Ok(::std::option::Option::Some((items, state)))
                },
            );
            ::futures_util::TryStreamExt::try_flatten(
                ::futures_util::TryStreamExt::map_ok(pages, |items| {
                    ::futures_util::stream::iter(
                        ::std::iter::IntoIterator::into_iter(items)
                            .map(::std::result::Result::Ok),
                    )
                }),
            )
        }
    }
}

/// The statements that take one page apart into `next` and `items`.
///
/// The next cursor is cloned out of the page, so that one living beside the items still reads after
/// they are moved out, and an absent list is an empty page.
/// Under lenient decoding the page's report is asked first whether a member on either path was
/// degraded — absent, unreadable, or a list with an element skipped — and the page is refused if
/// so, because a walk that stopped at a `None` could not tell the last page from a drifted one.
fn page_walk(
    pagination: &PaginationContract,
    body: Option<&TokenStream>,
    contracts: &Contracts,
    config: &Config,
    decoding: Decoding,
) -> TokenStream {
    let guard = decoding.is_lenient().then(|| {
        // Each member's site is the constant the holder's read form carries for it, spelled
        // through that type's path from here: nothing in the client restates a pointer the types
        // module owns.
        let sites = pagination
            .next_cursor
            .iter()
            .chain(&pagination.items)
            .map(|step| {
                let holder =
                    type_ref_in(&TypeRef::Named(step.holder), contracts, config, Scope::Edge);
                let constant = super::lenient::site_const(&step.rust_name);
                quote! { #holder::#constant.site() }
            });
        quote! {
            let degradations = page.degradations();
            if [#(#sites),*].into_iter().any(|site| degradations.touches(site)) {
                // The body is what the guard refuses; the status, the headers and the report are
                // what a caller still needs, so the page goes back whole with its body set aside.
                return ::std::result::Result::Err(Error::DegradedPage(
                    ::std::boxed::Box::new(page.map(|_| ())),
                ));
            }
        }
    });
    // The page keeps the cursor until its items are taken, so all but the cursor is borrowed.
    let to_cursor = pagination
        .next_cursor
        .split_last()
        .map(|(cursor, holders)| {
            let holders = holders.iter().map(|step| {
                let member = ident(&step.rust_name);
                // A holder is always there, but a read form has it in an `Option` all the same.
                if step.wraps.contains(&Wrap::Option) {
                    quote! { .and_then(|step| step.#member.as_ref()) }
                } else {
                    quote! { .map(|step| &step.#member) }
                }
            });
            let member = ident(&cursor.rust_name);
            let cursor = taken(
                &cursor.wraps,
                &quote! { ::std::clone::Clone::clone(&step.#member) },
            );
            quote! { #(#holders)* #cursor }
        });
    let items = pagination.items.iter().map(|step| {
        let member = ident(&step.rust_name);
        taken(&step.wraps, &quote! { step.#member })
    });
    quote! {
        let page = page_request.send().await?;
        #guard
        let page = page.into_value() #body;
        let next = ::std::option::Option::Some(&page) #to_cursor;
        let items = ::std::option::Option::Some(page) #(#items)* .unwrap_or_default();
    }
}

/// The step from an `Option` of a holder to an `Option` of the value that its `member` has in
/// `wraps`.
fn taken(wraps: &[Wrap], member: &TokenStream) -> TokenStream {
    let mut wraps = wraps.iter();
    let first = match wraps.next() {
        None => quote! { .map(|step| #member) },
        Some(Wrap::Option) => quote! { .and_then(|step| #member) },
        Some(Wrap::Presence) => quote! { .and_then(|step| #member.into_value()) },
        Some(Wrap::Box) => quote! { .map(|step| *#member) },
    };
    let rest = wraps.map(|wrap| match wrap {
        Wrap::Option => quote! { .flatten() },
        Wrap::Presence => quote! { .and_then(support::Presence::into_value) },
        Wrap::Box => quote! { .map(|value| *value) },
    });
    quote! { #first #(#rest)* }
}

/// A per-operation response type, and the tokens declaring it when one is needed.
struct Rendered {
    name: TokenStream,
    declaration: TokenStream,
}

/// What a successful call yields.
fn success_type(operation: &OperationContract, contracts: &Contracts, config: &Config) -> Rendered {
    let arms: Vec<&ResponseArm> = success_arms(operation);
    match arms.as_slice() {
        // Nothing declared succeeds and no `default` catches it either. The call still has a
        // success path — a status the document never mentioned is `UnexpectedStatus` — and there is
        // nothing left to hand back but unit.
        [] => Rendered {
            name: quote! { () },
            declaration: TokenStream::new(),
        },
        [only] => Rendered {
            name: arm_type(only, contracts, config),
            declaration: TokenStream::new(),
        },
        several => {
            let name = success_name(operation);
            let variants = several.iter().map(|arm| {
                let variant = format_ident!("{}", arm.rust_name.as_str());
                let ty = arm_variant_type(arm, contracts, config);
                let docs = docs_of(&arm.docs, config.docs);
                quote! { #docs #variant(#ty), }
            });
            let docs = format!(
                " The successful responses [`Client::{}`] declares.",
                operation.rust_name.as_str()
            );
            Rendered {
                name: quote! { #name },
                declaration: quote! {
                    #[doc = #docs]
                    #[derive(Debug, Clone)]
                    pub enum #name { #(#variants)* }
                },
            }
        }
    }
}

/// `FooSuccess`: the enum of an operation's successes, where it declares more than one.
pub(crate) fn success_name(operation: &OperationContract) -> proc_macro2::Ident {
    format_ident!(
        "{}{}",
        operation.rust_name.type_stem(),
        type_suffix::SUCCESS
    )
}

/// The arms a 2xx status can land in.
///
/// The `default` arm counts **only when the document declares no successful status at all**, which
/// is a shape real descriptions have: `default` means "anything not otherwise claimed", so with no
/// `2XX` beside it, a `200` is exactly that. Treating it as an error instead would report every
/// successful call as a failure. Where explicit success arms *do* exist, `default` stays a failure:
/// the document has already said what success looks like, and an undeclared success is a stranger.
pub(crate) fn success_arms(operation: &OperationContract) -> Vec<&ResponseArm> {
    let declared: Vec<&ResponseArm> = operation
        .responses
        .arms
        .iter()
        .filter(|arm| arm.status.is_success())
        .collect();
    if declared.is_empty() {
        return operation.responses.default.iter().collect();
    }
    declared
}

/// Whether the `default` arm is this operation's success as well as its failure.
fn default_is_success(operation: &OperationContract) -> bool {
    operation.responses.default.is_some()
        && !operation
            .responses
            .arms
            .iter()
            .any(|arm| arm.status.is_success())
}

/// What a declared failure carries.
fn error_type(operation: &OperationContract, contracts: &Contracts, config: &Config) -> Rendered {
    let arms: Vec<&ResponseArm> = operation
        .responses
        .arms
        .iter()
        .filter(|arm| !arm.status.is_success())
        .chain(&operation.responses.default)
        .collect();
    match arms.as_slice() {
        [] => Rendered {
            name: quote! { () },
            declaration: TokenStream::new(),
        },
        [only] => Rendered {
            name: arm_type(only, contracts, config),
            declaration: TokenStream::new(),
        },
        several => {
            let name = format_ident!("{}{}", operation.rust_name.type_stem(), type_suffix::ERROR);
            let variants = several.iter().map(|arm| {
                let variant = format_ident!("{}", arm.rust_name.as_str());
                let ty = arm_variant_type(arm, contracts, config);
                let docs = docs_of(&arm.docs, config.docs);
                quote! { #docs #variant(#ty), }
            });
            let docs = format!(
                " The failures [`Client::{}`] declares.",
                operation.rust_name.as_str()
            );
            Rendered {
                name: quote! { #name },
                declaration: quote! {
                    #[doc = #docs]
                    #[derive(Debug, Clone)]
                    pub enum #name { #(#variants)* }
                },
            }
        }
    }
}

/// The `send` method: build the URL, add the parameters, dispatch on the status.
/// What every response body is read with: the operation it answers, how, and the byte
/// representation.
#[derive(Clone, Copy)]
struct Reading<'a> {
    operation: &'a str,
    /// The operation's `operations::Operation` variant, which is what a degraded response names
    /// to the observer.
    variant: &'a proc_macro2::Ident,
    config: &'a Config,
    decoding: Decoding,
}

fn send(
    operation: &OperationContract,
    success: &TokenStream,
    failure: &TokenStream,
    reading: &Reading<'_>,
) -> TokenStream {
    let operation_name = reading.operation;
    let method = format_ident!("{}", operation.method.wire());
    let path = path_expression(operation);
    let query = query(operation);
    let headers = headers(operation);
    let flag = needs_content_type_flag(operation)
        .then(|| quote! { let mut declared_content_type = false; });
    let accept = accept_header(operation);
    let body = request_body(operation, operation_name);
    let transport = transport(operation);
    // Bound only where some arm reads a body: an operation whose every status is undeclared hands
    // the response back unread, and an unused binding is a lint the consumer would see.
    let reading_binding = (!operation.responses.arms.is_empty()
        || operation.responses.default.is_some())
    .then(|| quote! { let reading = self.reading.under(self.client.reading); });
    let dispatch = dispatch(operation, success, failure, reading);
    let typed_headers = operation
        .responses
        .arms
        .iter()
        .chain(&operation.responses.default)
        .any(|arm| !arm.headers.is_empty());
    let body_note = if reading.decoding.is_lenient() {
        let headers = typed_headers.then(|| {
            quote! {
                /// So are the headers a response declares: one that is absent or unreadable is
                /// `None` in its typed field, and reported beside the body's drift.
            }
        });
        quote! {
            ///
            /// The body is read leniently into its read form: `Ok` can be partial, with a
            /// member the description requires absent or unreadable — `None` — and the
            /// response's [`ResponseValue::degradations`] says what was tolerated.
            #headers
        }
    } else {
        TokenStream::new()
    };
    let header_errors = (typed_headers && !reading.decoding.is_lenient()).then(|| {
        quote! {
            /// A header a response declares that does not match its declaration is
            /// [`Error::HeaderDecode`].
        }
    });

    quote! {
        /// Perform the request.
        #body_note
        ///
        /// # Errors
        ///
        /// Returns [`Error`] when the request fails, when the server answers with a status the
        /// description declares as an error, when it answers with one the description does not
        /// declare at all, or when a body does not match the shape the description states.
        #header_errors
        pub async fn send(self) -> ::std::result::Result<ResponseValue<#success>, Error<#failure>> {
            let url = #path;
            let mut request = self.client.client().request(::reqwest::Method::#method, url);
            #flag
            #query
            #headers
            #accept
            #body
            if !self.headers.is_empty() {
                // Applied last, and reqwest replaces same-named headers here: a header set on
                // the request wins over everything the operation assembled for that name — a
                // declared parameter, the cookies, the body's content type.
                request = request.headers(self.headers);
            }
            let response = #transport;
            #reading_binding
            #dispatch
        }
    }
}

/// The expression that sends the assembled request.
///
/// An operation that requires a scheme the client sends goes through the client's held
/// credentials with its alternatives as a static list; every other operation sends the request as
/// assembled, so a description without such a scheme generates nothing for it.
fn transport(operation: &OperationContract) -> TokenStream {
    if operation.security.is_empty() {
        return quote! { request.send().await? };
    }
    let alternatives = operation
        .security
        .iter()
        .map(|schemes| quote! { &[#(#schemes),*] });
    quote! { self.client.credentials.send(request, &[#(#alternatives),*]).await? }
}

/// The URL expression: the base, then the template with its variables filled in, then the query
/// the URL string carries.
fn path_expression(operation: &OperationContract) -> TokenStream {
    let mut steps = Vec::new();
    for segment in operation.path.segments() {
        let variable_names: Vec<&str> = segment
            .pieces()
            .iter()
            .filter_map(|piece| match piece {
                Piece::Variable(name) => Some(name.as_str()),
                Piece::Literal(_) => None,
            })
            .collect();
        if variable_names.is_empty() {
            steps.push(quote! { url.push('/'); });
            for piece in segment.pieces() {
                let Piece::Literal(text) = piece else {
                    continue;
                };
                let mut characters = text.chars();
                match (characters.next(), characters.next()) {
                    (None, _) => {}
                    // `push_str` with a one-character literal is a lint the consumer sees, and
                    // a route like `stream.{container}` puts single characters between
                    // variables often enough for it to be worth the arm.
                    (Some(only), None) => steps.push(quote! { url.push(#only); }),
                    _ => steps.push(quote! { url.push_str(#text); }),
                }
            }
            continue;
        }
        // A segment with a variable is assembled apart and checked before it joins the URL: a
        // caller value of `.` or `..` renders a dot segment, which every WHATWG parser —
        // reqwest's included — folds away before the request leaves, so `/files/{id}/meta`
        // with `id = ".."` would silently ask for `/meta`. Percent-encoding cannot save it
        // (`%2E` segments normalize the same way), so the request is refused instead.
        // An empty segment is refused for the same reason: `/files/{id}` with `id = ""` asks
        // for `/files/`, the collection rather than one of its members.
        let mut piece_steps = Vec::new();
        for piece in segment.pieces() {
            match piece {
                Piece::Literal(text) => {
                    let mut characters = text.chars();
                    match (characters.next(), characters.next()) {
                        (None, _) => {}
                        (Some(only), None) => piece_steps.push(quote! { segment.push(#only); }),
                        _ => piece_steps.push(quote! { segment.push_str(#text); }),
                    }
                }
                Piece::Variable(name) => {
                    let Some(param) = operation.params.iter().find(|param| {
                        param.wire_name == *name && param.style.location() == Location::Path
                    }) else {
                        // Unreachable: an unbound variable took its operation out of the model.
                        continue;
                    };
                    let field = ident(&param.rust_name);
                    let style = style_tokens(param.style.style());
                    let explode = param.style.explode();
                    let wire = &param.wire_name;
                    let rendered = if param.style.style() == Style::Matrix {
                        quote! { support::style::matrix_segment(#wire, &value, #explode) }
                    } else {
                        quote! { support::style::path_segment(&value, #style, #explode) }
                    };
                    // Always a direct read: the contract records a path parameter as required
                    // whatever the document says, so the field is never an `Option`. Bound
                    // before serializing so the call receives a place of reference type — a
                    // literal `&` on a `Copy` field is a `needless_borrow` lint in the
                    // consumer's build.
                    piece_steps.push(quote! {
                        {
                            let value = &self.params.#field;
                            let value = ::serde_json::to_value(value)
                                .unwrap_or(::serde_json::Value::Null);
                            segment.push_str(&#rendered);
                        }
                    });
                }
            }
        }
        let blame = variable_names.first().copied().unwrap_or_default();
        steps.push(quote! {
            {
                let mut segment = ::std::string::String::new();
                #(#piece_steps)*
                if matches!(segment.as_str(), "" | "." | "..") {
                    return ::std::result::Result::Err(Error::UnsendablePath {
                        parameter: #blame,
                        rendered: segment,
                    });
                }
                url.push('/');
                url.push_str(&segment);
            }
        });
    }
    let query = url_query(operation);
    // An operation that declares its own server is sent there while the client still points at
    // the document's server; a client pointed anywhere else keeps the request there.
    let base = operation.server.as_ref().map_or_else(
        || quote! { self.client.base_url() },
        |server| {
            let (url, replaces) = (&server.url, &server.replaces);
            quote! {
                if self.client.base_url() == #replaces {
                    #url
                } else {
                    self.client.base_url()
                }
            }
        },
    );
    quote! {
        {
            let mut url = ::std::string::String::from(#base);
            #(#steps)*
            #query
            url
        }
    }
}

/// The query the URL string carries before reqwest adds the ordinary pairs: the one the path key
/// writes, then the pairs `allowReserved: true` routes around reqwest's encoder.
///
/// The written query is appended as written: the description supplies it, so the caller has
/// nothing to set, and `miro`'s bare `?` writes nothing.
///
/// reqwest's `.query(...)` percent-encodes every reserved character in the values it is handed,
/// which is exactly the spelling the flag turns off. These pairs are appended to the URL string
/// directly, through [`support::style::reserved_pair`]'s reserved-preserving encoding; pairs
/// reqwest adds afterwards join the query string behind them correctly.
fn url_query(operation: &OperationContract) -> TokenStream {
    let written = operation
        .path
        .query()
        .filter(|query| !query.is_empty())
        .map(|query| {
            let query = format!("?{query}");
            quote! { url.push_str(#query); }
        });
    let pairs: Vec<TokenStream> = operation
        .params_at(Location::Query)
        .filter(|param| param.style.allow_reserved())
        .map(|param| {
            let field = ident(&param.rust_name);
            let value_of = param_value(param);
            let pairs = query_pairs(param);
            let body = quote! {
                let value = #value_of;
                reserved.extend(#pairs);
            };
            read_param(param, &field, &body)
        })
        .collect();
    if pairs.is_empty() {
        return quote! { #written };
    }
    quote! {
        #written
        let mut reserved: ::std::vec::Vec<(::std::string::String, ::std::string::String)> =
            ::std::vec::Vec::new();
        #(#pairs)*
        for (name, value) in &reserved {
            // The first pair opens the query, unless the path key already did.
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&support::style::reserved_pair(name, value));
        }
    }
}

fn query(operation: &OperationContract) -> TokenStream {
    let pairs: Vec<TokenStream> = operation
        .params_at(Location::Query)
        .filter(|param| !param.style.allow_reserved())
        .map(|param| {
            let field = ident(&param.rust_name);
            let value_of = param_value(param);
            let pairs = query_pairs(param);
            let body = quote! {
                let value = #value_of;
                query.extend(#pairs);
            };
            read_param(param, &field, &body)
        })
        .collect();
    if pairs.is_empty() {
        return TokenStream::new();
    }
    quote! {
        let mut query: ::std::vec::Vec<(::std::string::String, ::std::string::String)> =
            ::std::vec::Vec::new();
        #(#pairs)*
        if !query.is_empty() {
            request = request.query(&query);
        }
    }
}

fn headers(operation: &OperationContract) -> TokenStream {
    let mut pieces = Vec::new();
    for param in operation.params_at(Location::Header) {
        let field = ident(&param.rust_name);
        let wire = &param.wire_name;
        let explode = param.style.explode();
        // A credential goes through the one shared helper that marks it sensitive.
        // Every other header is set directly, which keeps the helper call out of operations
        // that send no credential.
        let set = if param.credential {
            quote! {
                request = support::sensitive_header(
                    request,
                    #wire,
                    support::style::header_value(&value, #explode),
                );
            }
        } else {
            quote! {
                request = request.header(#wire, support::style::header_value(&value, #explode));
            }
        };
        let value_of = param_value(param);
        let body = quote! {
            let value = #value_of;
            #set
        };
        // The flag `body_content_type` reads: a set `Content-Type` parameter means the body's
        // automatic header stays home.
        let mark = (needs_content_type_flag(operation)
            && param.wire_name.eq_ignore_ascii_case("content-type"))
        .then(|| quote! { declared_content_type = true; });
        let body = quote! {
            #body
            #mark
        };
        // A declared optional `Accept` parameter outranks the media types the arms decode only
        // when the caller actually set it. Unset, those types still have to reach the wire —
        // suppressing them on the mere declaration would leave the server free to answer with a
        // type the client cannot read.
        let fallback = (!param.required
            && param.wire_name.eq_ignore_ascii_case("accept")
            && !operation.responses.accept.is_empty())
        .then(|| operation.responses.accept.join(", "));
        if let Some(decoded) = fallback {
            pieces.push(quote! {
                if let ::std::option::Option::Some(value) = &self.params.#field {
                    #body
                } else {
                    request = request.header(::reqwest::header::ACCEPT, #decoded);
                }
            });
        } else {
            pieces.push(read_param(param, &field, &body));
        }
    }

    let cookies: Vec<TokenStream> = operation
        .params_at(Location::Cookie)
        .map(|param| {
            let field = ident(&param.rust_name);
            let wire = &param.wire_name;
            let value_of = param_value(param);
            let body = quote! {
                let value = #value_of;
                cookies.push(support::style::cookie_pair(#wire, &value));
            };
            read_param(param, &field, &body)
        })
        .collect();
    if !cookies.is_empty() {
        // One `Cookie` header carrying every cookie parameter, which is how a cookie header is
        // written; one header per parameter would be a different request.
        pieces.push(quote! {
            let mut cookies: ::std::vec::Vec<::std::string::String> = ::std::vec::Vec::new();
            #(#cookies)*
            if !cookies.is_empty() {
                // A cookie is as likely a session as a preference, so the header is sensitive.
                request = support::sensitive_header(request, "cookie", cookies.join("; "));
            }
        });
    }
    quote! { #(#pieces)* }
}

/// The `Accept` header naming what the operation's response arms decode.
///
/// The client reads one media type per arm, and a request that never says which leaves a server
/// that offers several free to answer with one the client cannot read.
/// A declared `Accept` header parameter outranks it: the document already gave the caller that
/// knob, and two spellings of one header is a worse wire than either alone.
fn accept_header(operation: &OperationContract) -> TokenStream {
    if operation.responses.accept.is_empty()
        || operation.params.iter().any(|param| {
            param.style.location() == Location::Header
                && param.wire_name.eq_ignore_ascii_case("accept")
        })
    {
        return TokenStream::new();
    }
    let value = operation.responses.accept.join(", ");
    quote! {
        request = request.header(::reqwest::header::ACCEPT, #value);
    }
}

/// Read one input and do `body` with `value` bound to a reference to it.
///
/// A required input is a plain params field and reads directly; an optional one is an `if let`
/// where an unset value simply contributes nothing. Nothing here can refuse: whatever the
/// description requires already existed when the params struct was built.
fn read_param(
    param: &ParamContract,
    field: &proc_macro2::Ident,
    body: &TokenStream,
) -> TokenStream {
    if param.required {
        quote! {
            {
                let value = &self.params.#field;
                #body
            }
        }
    } else {
        quote! {
            if let ::std::option::Option::Some(value) = &self.params.#field {
                #body
            }
        }
    }
}

/// The header parameter the description names `Content-Type`, when it declares one.
///
/// Real documents do (cloudflare's R2 object upload stores the caller's type), and it makes the
/// request's content type *caller data*: the automatic body header has to yield to it, or the
/// wire carries two disagreeing values and the server reads whichever arrived first.
pub(super) fn content_type_param(operation: &OperationContract) -> Option<&ParamContract> {
    operation
        .params_at(Location::Header)
        .find(|param| param.wire_name.eq_ignore_ascii_case("content-type"))
}

/// Whether `send()` needs the `declared_content_type` flag: an *optional* declared
/// `Content-Type` parameter beside a body whose arm writes an explicit content type. A required
/// parameter always writes, so the body simply never does; plain `application/json` needs
/// nothing, because reqwest's `json` only fills the header in when it is absent; a multipart
/// body's type carries the boundary and is never overridden.
fn needs_content_type_flag(operation: &OperationContract) -> bool {
    let Some(param) = content_type_param(operation) else {
        return false;
    };
    !param.required
        && match &operation.body {
            Some(BodyContract::Json { content_type, .. }) => content_type != "application/json",
            Some(
                BodyContract::Form { .. } | BodyContract::Text { .. } | BodyContract::Bytes { .. },
            ) => true,
            Some(BodyContract::Multipart { .. }) | None => false,
        }
}

/// The body's own content-type write, deferring to a declared `Content-Type` parameter.
fn body_content_type(operation: &OperationContract, value: &str) -> TokenStream {
    match content_type_param(operation) {
        // Required: the parameter always wrote the header, and appending a second value would
        // put two disagreeing spellings on the wire.
        Some(param) if param.required => TokenStream::new(),
        Some(_) => quote! {
            if !declared_content_type {
                request = request.header(::reqwest::header::CONTENT_TYPE, #value);
            }
        },
        None => quote! {
            request = request.header(::reqwest::header::CONTENT_TYPE, #value);
        },
    }
}

fn request_body(operation: &OperationContract, operation_name: &str) -> TokenStream {
    let Some(contract) = &operation.body else {
        return TokenStream::new();
    };
    let not_a_form = quote! {
        Error::Decode(support::DecodeError::new(
            ::reqwest::StatusCode::BAD_REQUEST,
            ::serde::de::Error::custom(support::NotAForm::new(#operation_name)),
        ))
    };
    let inner = match contract {
        BodyContract::Json { content_type, .. } => {
            if content_type == "application/json" {
                quote! { request = request.json(body); }
            } else {
                // reqwest's `json` writes `application/json` only when the header is absent, so
                // the declared spelling set first is the one the wire carries.
                let set = body_content_type(operation, content_type);
                quote! {
                    #set
                    request = request.json(body);
                }
            }
        }
        // A form or multipart body whose value is not an object has no member names, so there is
        // nothing to name its members after. That is a body the document typed as something other
        // than an object, and reporting it at send time is the only place it can be reported: the
        // type is legal Rust and the failure is about this one call.
        BodyContract::Form { specs, .. } => {
            let specs = form_specs(specs);
            let set = body_content_type(operation, "application/x-www-form-urlencoded");
            quote! {
                let value = support::to_value(body, #operation_name).map_err(Error::Decode)?;
                let form = support::style::form_body(&value, #specs).ok_or_else(|| #not_a_form)?;
                #set
                request = request.body(form);
            }
        }
        BodyContract::Multipart { parts, .. } => {
            let parts = part_specs(parts);
            quote! {
                let value = support::to_value(body, #operation_name).map_err(Error::Decode)?;
                let (content_type, bytes) =
                    support::multipart::body(&value, #parts).ok_or_else(|| #not_a_form)?;
                request = request
                    .header(::reqwest::header::CONTENT_TYPE, content_type)
                    .body(bytes);
            }
        }
        // Text and bytes write the same statement; what differs is the *type* the params struct
        // holds, which `body_type` decides. `reqwest::Body` takes both a `String` and a `Vec<u8>`.
        BodyContract::Text { content_type, .. } | BodyContract::Bytes { content_type, .. } => {
            let set = body_content_type(operation, content_type);
            quote! {
                #set
                request = request.body(body.clone());
            }
        }
    };
    if contract.required() {
        quote! {
            {
                let body = &self.params.body;
                #inner
            }
        }
    } else {
        quote! {
            if let ::std::option::Option::Some(body) = &self.params.body {
                #inner
            }
        }
    }
}

/// The part table for a multipart body, as a `const` slice.
///
/// A table rather than a call per part: the loop lives in the shipped support module and is
/// compiled once for the crate, instead of being unrolled into every operation that sends a form.
pub(super) fn part_specs(parts: &[PartSpec]) -> TokenStream {
    let rows = parts.iter().map(|part| {
        let name = &part.wire_name;
        let kind = format_ident!(
            "{}",
            match part.kind {
                PartKind::Text => "Text",
                PartKind::File => "File",
                PartKind::Json => "Json",
            }
        );
        let repeated = part.repeated;
        let content_type = part.content_type.as_ref().map_or_else(
            || quote! { ::std::option::Option::None },
            |content_type| quote! { ::std::option::Option::Some(#content_type) },
        );
        quote! {
            support::multipart::PartSpec {
                name: #name,
                kind: support::multipart::PartKind::#kind,
                repeated: #repeated,
                content_type: #content_type,
            }
        }
    });
    quote! { &[#(#rows),*] }
}

/// The same, for the members of a form body whose `encoding` said something about them.
pub(super) fn form_specs(specs: &[FormSpec]) -> TokenStream {
    let rows = specs.iter().map(|spec| {
        let name = &spec.wire_name;
        let style = style_tokens(spec.style);
        let explode = spec.explode;
        let array = super::server::option_tokens(spec.array);
        let object = super::server::option_tokens(spec.object);
        quote! {
            support::style::FormSpec {
                name: #name, style: #style, explode: #explode, array: #array, object: #object,
            }
        }
    });
    quote! { &[#(#rows),*] }
}

/// Turn the response into the operation's declared arms.
fn dispatch(
    operation: &OperationContract,
    success: &TokenStream,
    failure: &TokenStream,
    reading: &Reading<'_>,
) -> TokenStream {
    let successes: Vec<&ResponseArm> = operation
        .responses
        .arms
        .iter()
        .filter(|arm| arm.status.is_success())
        .collect();
    let failures: Vec<&ResponseArm> = operation
        .responses
        .arms
        .iter()
        .filter(|arm| !arm.status.is_success())
        .collect();
    let claims_success = default_is_success(operation);
    // Counted exactly as [`error_type`] counts them, because the two answers have to be the same
    // one: it declares the enum, this decides whether to put a body in a variant of it. They were
    // allowed to disagree, and the case that told them apart is a document with a non-2xx arm and a
    // `default` that claims success — `weather-gov` writes a `302` and a `default` and no `2XX`.
    // `error_type` saw two arms and declared the enum; this saw one and left the body unwrapped, so
    // the generated code asked the *enum* to deserialize. It derives `Debug, Clone` and nothing
    // else, so the client did not compile at all. A `default` is a failure arm whenever it exists —
    // claiming success as well does not stop `_ =>` from decoding through it.
    let wrapped_failure = failures.len() + usize::from(operation.responses.default.is_some()) > 1;

    let success_arms = arm_matches(&successes, success, successes.len() > 1, false, reading);
    let failure_arms = arm_matches(&failures, failure, wrapped_failure, true, reading);
    let ranges: BTreeSet<u8> = operation
        .responses
        .arms
        .iter()
        .filter_map(|arm| match arm.status {
            crate::api::StatusPattern::Range(hundreds) => Some(hundreds),
            crate::api::StatusPattern::Exact(_) => None,
        })
        .collect();
    // Clippy reports this lint only when the exact arm is the range's lower bound; an interior
    // exact arm such as `404` before `4XX` is intentionally accepted, so expecting it there would
    // create an unfulfilled-lint warning in the generated crate.
    let overlapping = operation.responses.arms.iter().any(|arm| match arm.status {
        crate::api::StatusPattern::Exact(code) => {
            code % 100 == 0 && ranges.contains(&u8::try_from(code / 100).unwrap_or(u8::MAX))
        }
        crate::api::StatusPattern::Range(_) => false,
    });
    let overlap = overlapping.then(|| {
        quote! {
            #[expect(
                clippy::match_overlapping_arm,
                reason = "OpenAPI gives an exact status precedence over its declared status range"
            )]
        }
    });
    let fallback = match (&operation.responses.default, claims_success) {
        // No `default`: a status the document never mentioned has no shape progeny has ever seen.
        (None, _) => quote! {
            _ => ::std::result::Result::Err(
                Error::UnexpectedStatus(::std::boxed::Box::new(response)),
            ),
        },
        // A `default` beside declared successes catches what they do not, which is a failure.
        (Some(arm), false) => {
            let decoded = decode(arm, failure, wrapped_failure, reading);
            quote! {
                _ => ::std::result::Result::Err(
                    Error::Declared(::std::boxed::Box::new(#decoded)),
                ),
            }
        }
        // A `default` and nothing else: it is the whole contract, so a 2xx through it succeeded.
        (Some(arm), true) => {
            let ok = decode(arm, success, false, reading);
            let err = decode(arm, failure, wrapped_failure, reading);
            quote! {
                200..=299 => ::std::result::Result::Ok(#ok),
                _ => ::std::result::Result::Err(
                    Error::Declared(::std::boxed::Box::new(#err)),
                ),
            }
        }
    };
    quote! {
        let status = response.status().as_u16();
        // OpenAPI says an exact status claims a response before a range does, so a document
        // declaring both `400` and `4XX` gets deliberately overlapping arms in that order.
        #overlap
        match status {
            #(#success_arms)*
            #(#failure_arms)*
            #fallback
        }
    }
}

/// One `match` arm per declared status.
fn arm_matches(
    arms: &[&ResponseArm],
    ty: &TokenStream,
    wrapped: bool,
    is_error: bool,
    reading: &Reading<'_>,
) -> Vec<TokenStream> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for arm in arms {
        let pattern = match arm.status {
            crate::api::StatusPattern::Exact(code) => {
                if !seen.insert(u32::from(code)) {
                    continue;
                }
                quote! { #code }
            }
            crate::api::StatusPattern::Range(hundreds) => {
                let low = u16::from(hundreds) * 100;
                let high = low + 99;
                quote! { #low..=#high }
            }
        };
        let decoded = decode(arm, ty, wrapped, reading);
        out.push(if is_error {
            quote! {
                #pattern => ::std::result::Result::Err(
                    Error::Declared(::std::boxed::Box::new(#decoded)),
                ),
            }
        } else {
            quote! { #pattern => ::std::result::Result::Ok(#decoded), }
        });
    }
    out
}

/// Parse the body, read the arm's typed headers beside it, and put the result in its variant, if
/// the operation needed variants.
///
/// Written as a `map` over the response rather than as a `let` and a rebuild, so the body is never
/// bound to a name: a `204` arm's body is `()`, and binding a unit is a lint the consumer sees.
///
/// A lenient arm that types a header records what reading it tolerated in the response's own
/// report before the observer sees the response, so one call to the observer covers the body and
/// the headers, whatever the body is.
fn decode(
    arm: &ResponseArm,
    ty: &TokenStream,
    wrapped: bool,
    reading: &Reading<'_>,
) -> TokenStream {
    let lenient = reading.decoding.is_lenient();
    let body = match &arm.body {
        // A JSON body is read leniently where the configuration says so, with the response's
        // own position as the root site.
        ResponseBody::Json { .. } if lenient => {
            let operation = reading.operation;
            let origin = arm.origin.to_string();
            quote! {
                support::decode_lenient(
                    response,
                    reading,
                    support::Site::new(
                        #operation,
                        #origin,
                        ::std::option::Option::None,
                    ),
                )
                .await?
            }
        }
        ResponseBody::Json { .. } => quote! { support::decode_json(response, reading).await? },
        ResponseBody::Empty => quote! { support::decode_empty(response, reading).await? },
        ResponseBody::Text { .. } => quote! { support::decode_text(response, reading).await? },
        ResponseBody::Bytes { .. } => match reading.config.formats.bytes {
            BytesRepr::Vec => quote! { support::decode_bytes(response, reading).await? },
            BytesRepr::Bytes => {
                quote! {
                    support::decode_bytes(response, reading).await?
                        .map(::bytes::Bytes::from)
                }
            }
        },
    };
    let observed = |response: TokenStream| {
        let variant = reading.variant;
        quote! { observed(self.client, operations::Operation::#variant, #response) }
    };
    let decoded = if let Some(types) = &arm.header_types {
        let group = ident(&types.group);
        let payload = ident(&types.payload);
        let join = if has_body(arm) {
            quote! { |body| #payload { body, headers } }
        } else {
            quote! { |()| #payload { headers } }
        };
        if lenient {
            let joined = observed(quote! { decoded.map(#join) });
            quote! {
                {
                    let mut decoded = #body;
                    let headers = decoded.read_headers(#group::read);
                    #joined
                }
            }
        } else {
            quote! {
                {
                    let decoded = #body;
                    let headers = #group::read(decoded.status(), decoded.headers())?;
                    decoded.map(#join)
                }
            }
        }
    } else if lenient && matches!(arm.body, ResponseBody::Json { .. }) {
        // The client's observer is shown what a lenient body decode tolerated.
        observed(body)
    } else {
        body
    };
    if !wrapped {
        return decoded;
    }
    let variant = format_ident!("{}", arm.rust_name.as_str());
    if response_body_is_boxed(&arm.body) || arm.header_types.is_some() {
        quote! {
            #decoded
                .map(::std::boxed::Box::new)
                .map(#ty::#variant)
        }
    } else {
        quote! { #decoded.map(#ty::#variant) }
    }
}

/// The type one arm decodes to: its payload where it types a header, and its body otherwise.
fn arm_type(arm: &ResponseArm, contracts: &Contracts, config: &Config) -> TokenStream {
    let Some(types) = &arm.header_types else {
        return response_type_path(&arm.body, contracts, config);
    };
    let payload = ident(&types.payload);
    quote! { #payload }
}

/// The same, as a variant of a response enum holds it: indirected like every non-empty payload.
fn arm_variant_type(arm: &ResponseArm, contracts: &Contracts, config: &Config) -> TokenStream {
    let Some(types) = &arm.header_types else {
        return response_enum_type_path(&arm.body, contracts, config);
    };
    let payload = ident(&types.payload);
    quote! { Box<#payload> }
}

fn has_body(arm: &ResponseArm) -> bool {
    !matches!(arm.body, ResponseBody::Empty)
}

/// The header group and the payload of every arm of the operation that types a header.
///
/// One each per arm, the `default` arm's included, even where it is the operation's success as
/// well as its failure.
fn payloads(
    operation: &OperationContract,
    contracts: &Contracts,
    config: &Config,
    decoding: Decoding,
) -> TokenStream {
    let rendered = operation
        .responses
        .arms
        .iter()
        .chain(&operation.responses.default)
        .filter_map(|arm| {
            let types = arm.header_types.as_ref()?;
            Some((arm, types))
        })
        .map(|(arm, types)| {
            let group = header_group(operation, arm, types, contracts, config, decoding);
            let payload = payload_struct(operation, arm, types, contracts, config);
            quote! {
                #group
                #payload
            }
        });
    quote! { #(#rendered)* }
}

/// What an arm that types a header decodes to: its body, where it declares one, and its headers.
fn payload_struct(
    operation: &OperationContract,
    arm: &ResponseArm,
    types: &HeaderTypes,
    contracts: &Contracts,
    config: &Config,
) -> TokenStream {
    let name = ident(&types.payload);
    let group = ident(&types.group);
    let status = super::server::status_label(arm);
    let method = operation.rust_name.as_str();
    let summary = if has_body(arm) {
        format!(" The {status} response of [`Client::{method}`]: its body and its typed headers.")
    } else {
        format!(" The {status} response of [`Client::{method}`]: its typed headers, and no body.")
    };
    let prose = docs_prose(&arm.docs, config.docs);
    let described = (!prose.is_empty()).then(|| {
        quote! {
            #[doc = ""]
            #prose
        }
    });
    let body = has_body(arm).then(|| {
        let ty = response_type_path(&arm.body, contracts, config);
        quote! {
            /// The body.
            pub body: #ty,
        }
    });
    quote! {
        #[doc = #summary]
        #described
        #[derive(Debug, Clone)]
        pub struct #name {
            #body
            /// The headers the response declares, each in its typed field.
            pub headers: #group,
        }
    }
}

/// The struct an arm's typed headers are read into, and its reader.
///
/// Typed fields only, with no `raw` map of the server's kind: every header the response carries,
/// these included, stays on `ResponseValue::headers` as it arrived.
/// Lives in the client module because its reader names `reqwest`'s header map, which the shared
/// types crate does not depend on.
///
/// Read leniently, every field is an `Option`, as a read form's member is, and one that is absent
/// or unreadable is recorded in the response's report.
/// Read strictly, a required header is a plain field, and a required header that is absent or any
/// header that does not read as its type fails the response.
fn header_group(
    operation: &OperationContract,
    arm: &ResponseArm,
    types: &HeaderTypes,
    contracts: &Contracts,
    config: &Config,
    decoding: Decoding,
) -> TokenStream {
    let lenient = decoding.is_lenient();
    let name = ident(&types.group);
    let doc = format!(
        " The headers `{}` declares for its {} response, typed.",
        operation.rust_name,
        super::server::status_label(arm)
    );
    let fields = arm.headers.iter().map(|header| {
        let field = ident(&header.rust_name);
        let ty = type_tokens(&header.ty, contracts, config);
        let ty = if lenient || !header.required {
            quote! { ::std::option::Option<#ty> }
        } else {
            ty
        };
        let docs = header_docs(header, decoding, config);
        quote! { #docs pub #field: #ty, }
    });
    // Each header is read by the support runtime from its row, which spells the rules once.
    let group = name.to_string();
    let reads = arm.headers.iter().map(|header| {
        let field = ident(&header.rust_name);
        let row = header_row(header);
        if lenient {
            quote! { #field: support::lenient_header(headers, report, #group, &#row), }
        } else {
            quote! { #field: support::strict_header(status, headers, &#row)?, }
        }
    });
    let deprecated = arm.headers.iter().any(|header| header.docs.deprecated).then(|| {
        quote! {
            #[expect(deprecated, reason = "the description still declares the deprecated header, so it is still read")]
        }
    });
    let (contract, read) = if lenient {
        (
            quote! {
                /// Every field is optional, as a read form's member is: a header that is absent, or
                /// whose value does not read as its type, is `None`, and the response's
                /// [`ResponseValue::degradations`] say which.
            },
            quote! {
                /// Every typed header, with what reading them tolerated in the response's report.
                #deprecated
                fn read(headers: &::reqwest::header::HeaderMap, report: &mut Degradations) -> Self {
                    Self { #(#reads)* }
                }
            },
        )
    } else {
        (
            quote! {
                /// A header the description requires is a plain field and any other an `Option`:
                /// a required header that is absent, or a header whose value does not read as its
                /// type, fails the response with [`Error::HeaderDecode`].
            },
            quote! {
                /// Every typed header, or why the response fails.
                #deprecated
                fn read(
                    status: ::reqwest::StatusCode,
                    headers: &::reqwest::header::HeaderMap,
                ) -> ::std::result::Result<Self, ::std::boxed::Box<HeaderDecodeError>> {
                    ::std::result::Result::Ok(Self { #(#reads)* })
                }
            },
        )
    };
    quote! {
        #[doc = #doc]
        ///
        #contract
        /// Every header the response carries, these included, is also on
        /// [`ResponseValue::headers`], as it arrived.
        #[derive(Debug, Clone)]
        pub struct #name {
            #(#fields)*
        }

        impl #name {
            #read
        }
    }
}

/// The row a generated reader hands the support runtime for one header: everything its rules
/// need, spelled from the finalized contract.
fn header_row(header: &ResponseHeader) -> TokenStream {
    let name = &header.wire_name;
    let origin = header.origin.to_string();
    let required = header.required;
    let json = header.style.content();
    let list = header.style.array() && !json;
    let spelled = header.spelled;
    quote! {
        support::HeaderRow {
            name: #name,
            origin: #origin,
            required: #required,
            json: #json,
            list: #list,
            spelled: #spelled,
        }
    }
}

/// One typed header's doc comment: the wire name it is read from, then what the description says
/// about it or, where it says nothing, where it is declared, and what its requirement means here.
fn header_docs(header: &ResponseHeader, decoding: Decoding, config: &Config) -> TokenStream {
    let name = format!(" The `{}` header.", header.wire_name);
    let prose = docs_prose(&header.docs, config.docs);
    let described = if prose.is_empty() {
        let origin = one_line(&format!(" Generated from `{}`.", header.origin));
        quote! { #[doc = #origin] }
    } else {
        prose
    };
    let required = header.required.then(|| {
        if decoding.is_lenient() {
            quote! {
                ///
                /// The description requires it; a response without it reads as `None`, and its
                /// report says so.
            }
        } else {
            quote! {
                ///
                /// The description requires it, so a response without it fails.
            }
        }
    });
    let deprecated = header.docs.deprecated.then(|| quote! { #[deprecated] });
    quote! {
        #[doc = #name]
        #[doc = ""]
        #described
        #required
        #deprecated
    }
}

/// The type a request body has in the params struct and the handler, spelled from `scope`.
pub(crate) fn body_type(
    body: &BodyContract,
    contracts: &Contracts,
    config: &Config,
    scope: Scope,
) -> TokenStream {
    match body {
        BodyContract::Json { ty, .. }
        | BodyContract::Form { ty, .. }
        | BodyContract::Multipart { ty, .. } => type_ref_in(ty, contracts, config, scope),
        // Text rather than bytes, because that is what the caller has. The one place the byte
        // representation is a choice is a body the document said nothing about the shape of.
        BodyContract::Text { .. } => quote! { ::std::string::String },
        BodyContract::Bytes { .. } => match config.formats.bytes {
            BytesRepr::Vec => quote! { ::std::vec::Vec<u8> },
            BytesRepr::Bytes => quote! { ::bytes::Bytes },
        },
    }
}

pub(super) fn style_tokens(style: Style) -> TokenStream {
    let name = match style {
        Style::Form => "Form",
        Style::Simple => "Simple",
        Style::Label => "Label",
        Style::Matrix => "Matrix",
        Style::SpaceDelimited => "SpaceDelimited",
        Style::PipeDelimited => "PipeDelimited",
        Style::DeepObject => "DeepObject",
    };
    let ident = format_ident!("{name}");
    quote! { support::style::Style::#ident }
}

/// Whether the operation takes any input beyond the client itself.
///
/// One with none gets no params struct at all: an accessor with no argument states "no input"
/// better than an empty literal would, and gaining a first input still changes the accessor's
/// signature, so the compile error on drift is kept.
pub(crate) fn takes_params(operation: &OperationContract) -> bool {
    !operation.params.is_empty() || operation.body.is_some()
}

/// `FooParams`: the caller-built struct of every input the operation takes.
pub(crate) fn params_name(operation: &OperationContract) -> proc_macro2::Ident {
    format_ident!("{}{}", operation.rust_name.type_stem(), type_suffix::PARAMS)
}

/// `FooRequest`: the params bound to a client, ready to send.
fn request_name(operation: &OperationContract) -> proc_macro2::Ident {
    format_ident!(
        "{}{}",
        operation.rust_name.type_stem(),
        type_suffix::REQUEST
    )
}

fn ident(name: &RustIdent) -> proc_macro2::Ident {
    format_ident!("{}", name.as_str())
}

/// The pairs that a query parameter is written as, from its JSON value in `value`.
fn query_pairs(param: &ParamContract) -> TokenStream {
    let wire = &param.wire_name;
    let style = style_tokens(param.style.style());
    let explode = param.style.explode();
    quote! { support::style::query_pairs(#wire, &value, #style, #explode) }
}

/// The JSON value a parameter is serialized from.
///
/// A parameter declared with `content` is a JSON document: its value is that document's text,
/// which the style then writes as it would any string.
fn param_value(param: &ParamContract) -> TokenStream {
    if param.style.content() {
        quote! {
            ::serde_json::Value::String(::serde_json::to_string(value).unwrap_or_default())
        }
    } else {
        quote! { ::serde_json::to_value(value).unwrap_or(::serde_json::Value::Null) }
    }
}
