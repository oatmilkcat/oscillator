use proc_macro::TokenStream;
use quote::quote;
use syn::{
    Expr, Ident, Path, Token, TypeParamBound,
    parse::{Parse, ParseStream},
    parse_macro_input,
    punctuated::Punctuated,
};

struct FormatConstQueryInput {
    type_ident: Ident,
    bounds: Punctuated<TypeParamBound, Token![+]>,
    template: Expr,
    args: Vec<Ident>,
}

impl Parse for FormatConstQueryInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // 1. Parse `O: TraitBound`
        let type_ident: Ident = input.parse()?;
        input.parse::<Token![:]>()?;

        let bounds = Punctuated::<TypeParamBound, Token![+]>::parse_separated_nonempty(input)?;
        input.parse::<Token![,]>()?;

        // 2. Parse the SQL string literal
        let template: Expr = input.parse()?;

        // 3. Parse the dynamic constant arguments (e.g., O::SELECT_IMAGES)
        let mut args = Vec::new();
        while input.parse::<Token![,]>().is_ok() {
            if input.is_empty() {
                break;
            }

            // Parse as a Path (which handles `O::SELECT_IMAGES` or just `SELECT_IMAGES`)
            let path: Path = input.parse()?;

            // Extract JUST the final identifier (e.g., `SELECT_IMAGES`)
            let ident = path.segments.last().unwrap().ident.clone();
            args.push(ident);
        }

        Ok(FormatConstQueryInput {
            type_ident,
            bounds,
            template,
            args,
        })
    }
}

#[proc_macro]
pub fn format_const_query(input: TokenStream) -> TokenStream {
    let FormatConstQueryInput {
        type_ident,
        bounds,
        template,
        args,
    } = parse_macro_input!(input as FormatConstQueryInput);

    // Map each identifier to `InnerT::IDENTIFIER` inside the inner struct
    let assoc_args = args.iter().map(|ident| quote!(InnerT::#ident));

    let expanded = quote!({
        // Notice we use `InnerT` here. This prevents the compiler from confusing
        // the inner generic with the outer function's generic parameter.
        struct __ConstQueryBuilder<InnerT: ?Sized + #bounds>(::std::marker::PhantomData<InnerT>);

        impl<InnerT: ?Sized + #bounds> __ConstQueryBuilder<InnerT> {
            const QUERY: &'static str = ::const_format::formatcp!(
                #template,
                #(#assoc_args),*
            );
        }

        // Finally, resolve the struct using the outer `O` type
        __ConstQueryBuilder::<#type_ident>::QUERY
    });

    TokenStream::from(expanded)
}
