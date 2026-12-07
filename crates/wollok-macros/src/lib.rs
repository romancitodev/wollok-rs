use proc_macro::TokenStream;
use quote::quote;
use syn::{ImplItem, ItemImpl, LitStr, parse_macro_input};

#[proc_macro_attribute]
pub fn object(attr: TokenStream, item: TokenStream) -> TokenStream {
  let name = parse_macro_input!(attr as LitStr);
  let mut block = parse_macro_input!(item as ItemImpl);
  let mut variadics = Vec::new();

  for item in &mut block.items {
    let ImplItem::Fn(method) = item else { continue };
    let before = method.attrs.len();

    method
      .attrs
      .retain(|attr| !attr.path().is_ident("variadic"));

    if method.attrs.len() < before {
      variadics.push(method.sig.ident.clone());
    }
  }

  let ty = &block.self_ty;
  let names: Vec<String> = variadics.iter().map(ToString::to_string).collect();
  quote! {
    #block

    impl #ty {
      pub fn install(natives: &mut ::wollok_vm::native::NativeTable) {
        #( natives.register_variadic(#name, #names, Self::#variadics); )*
      }
    }
  }
  .into()
}
