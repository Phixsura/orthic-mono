//! Procedural macros for orthic telemetry and error handling.
//!
//! Provides the `FromBizError` derive macro for automatic conversion
//! from domain errors to `BizError`.

use proc_macro::TokenStream;
use quote::quote;
use syn::{parse_macro_input, Attribute, Data, DeriveInput, Expr, Fields, Lit};

/// Derive macro for converting error enums to `BizError`.
///
/// # Usage
///
/// ```ignore
/// use orthic_common::{BizError, ErrorCode, FromBizError};
///
/// #[derive(Debug, thiserror::Error, FromBizError)]
/// pub enum DomainError {
///     #[error("validation failed: {0}")]
///     #[biz_error(code = "ErrorCode::INVALID_PARAM")]
///     Validation(String),
///
///     #[error("not found: {0}")]
///     #[biz_error(code = "ErrorCode::NOT_FOUND")]
///     NotFound(String),
///
///     #[error("unauthorized")]
///     #[biz_error(code = "ErrorCode::UNAUTHORIZED", message = "Authentication failed")]
///     Unauthorized,
/// }
/// ```
///
/// # Attributes
///
/// - `code`: Required. The `ErrorCode` constant to use.
/// - `message`: Optional. Override the error message. If not specified,
///   uses the `#[error("...")]` message from thiserror.
#[proc_macro_derive(FromBizError, attributes(biz_error))]
pub fn derive_from_biz_error(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let name = &input.ident;

    let data = match &input.data {
        Data::Enum(data) => data,
        _ => {
            return syn::Error::new_spanned(input, "FromBizError can only be derived for enums")
                .to_compile_error()
                .into();
        }
    };

    let match_arms: Vec<_> = data
        .variants
        .iter()
        .map(|variant| {
            let variant_name = &variant.ident;
            let biz_error_attr = find_biz_error_attr(&variant.attrs);

            let (code_path, custom_message) = match biz_error_attr {
                Some(attr) => match parse_biz_error_attr(attr) {
                    Ok(result) => result,
                    Err(e) => return e.to_compile_error(),
                },
                None => {
                    return syn::Error::new_spanned(
                        variant,
                        "Missing #[biz_error(code = \"...\")] attribute",
                    )
                    .to_compile_error();
                }
            };

            let code_tokens: proc_macro2::TokenStream = code_path.parse().unwrap_or_else(|_| {
                syn::Error::new_spanned(variant, format!("Invalid code path: {}", code_path))
                    .to_compile_error()
            });

            // Generate pattern matching based on variant fields
            let (pattern, message_expr) = match &variant.fields {
                Fields::Unit => {
                    let msg = custom_message.unwrap_or_else(|| variant_name.to_string());
                    (quote! {}, quote! { #msg.to_string() })
                }
                Fields::Unnamed(fields) => {
                    let field_names: Vec<_> = (0..fields.unnamed.len())
                        .map(|i| syn::Ident::new(&format!("f{}", i), proc_macro2::Span::call_site()))
                        .collect();
                    let pattern = quote! { (#(#field_names),*) };

                    // Use custom message or first field as message
                    let msg_expr = if let Some(msg) = custom_message {
                        quote! { #msg.to_string() }
                    } else if !field_names.is_empty() {
                        let first = &field_names[0];
                        quote! { #first.to_string() }
                    } else {
                        let msg = variant_name.to_string();
                        quote! { #msg.to_string() }
                    };
                    (pattern, msg_expr)
                }
                Fields::Named(fields) => {
                    let field_names: Vec<_> = fields
                        .named
                        .iter()
                        .map(|f| f.ident.as_ref().unwrap())
                        .collect();
                    let pattern = quote! { { #(#field_names),* } };

                    // Use custom message or first field as message
                    let msg_expr = if let Some(msg) = custom_message {
                        quote! { #msg.to_string() }
                    } else if !field_names.is_empty() {
                        let first = &field_names[0];
                        quote! { #first.to_string() }
                    } else {
                        let msg = variant_name.to_string();
                        quote! { #msg.to_string() }
                    };
                    (pattern, msg_expr)
                }
            };

            quote! {
                #name::#variant_name #pattern => {
                    ::orthic_common::BizError::new(#code_tokens, #message_expr)
                }
            }
        })
        .collect();

    let expanded = quote! {
        impl ::orthic_common::IntoBizError for #name {
            fn into_biz_error(self) -> ::orthic_common::BizError {
                match &self {
                    #(#match_arms),*
                }
            }
        }
    };

    expanded.into()
}

fn find_biz_error_attr(attrs: &[Attribute]) -> Option<&Attribute> {
    attrs.iter().find(|attr| attr.path().is_ident("biz_error"))
}

fn parse_biz_error_attr(attr: &Attribute) -> syn::Result<(String, Option<String>)> {
    let mut code = String::new();
    let mut message = None;

    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("code") {
            let value: Expr = meta.value()?.parse()?;
            if let Expr::Lit(expr_lit) = value {
                if let Lit::Str(lit) = expr_lit.lit {
                    code = lit.value();
                }
            }
        } else if meta.path.is_ident("message") {
            let value: Expr = meta.value()?.parse()?;
            if let Expr::Lit(expr_lit) = value {
                if let Lit::Str(lit) = expr_lit.lit {
                    message = Some(lit.value());
                }
            }
        }
        Ok(())
    })?;

    Ok((code, message))
}
