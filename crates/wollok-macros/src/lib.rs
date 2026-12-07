use proc_macro::TokenStream;
use quote::quote;
use syn::{ImplItem, ItemImpl, LitStr, parse_macro_input};

fn expand(attr: TokenStream, item: TokenStream) -> TokenStream {
  let name = parse_macro_input!(attr as LitStr);
  let mut block = parse_macro_input!(item as ItemImpl);
  let mut variadics = Vec::new();
  let mut methods = Vec::new();

  for item in &mut block.items {
    let ImplItem::Fn(method) = item else { continue };
    if take_attr(&mut method.attrs, "variadic") {
      variadics.push(method.sig.ident.clone());
    }
    if take_attr(&mut method.attrs, "method") {
      let ident = method.sig.ident.clone();
      let wlk = camel_case(&ident.to_string());
      let arity = u8::try_from(method.sig.inputs.len() - 3).expect("too many params");
      let idx = (0..usize::from(arity)).map(syn::Index::from);
      methods.push(quote! {
        natives.register(#name, #wlk, #arity, |vm, program, this, args| {
          Self::#ident(vm, program, this #(, args[#idx])*)
        });
      });
    }
  }

  let ty = &block.self_ty;
  let names: Vec<String> = variadics.iter().map(ToString::to_string).collect();
  quote! {
    #block

    impl #ty {
      pub fn install(natives: &mut ::wollok_vm::native::NativeTable) {
        #( natives.register_variadic(#name, #names, Self::#variadics); )*
        #( #methods )*
      }
    }
  }
  .into()
}

fn take_attr(attrs: &mut Vec<syn::Attribute>, name: &str) -> bool {
  let before = attrs.len();
  attrs.retain(|attr| !attr.path().is_ident(name));
  attrs.len() < before
}

fn camel_case(snake: &str) -> String {
  let mut upper = false;
  snake
    .chars()
    .filter_map(|c| {
      if c == '_' {
        upper = true;
        None
      } else if std::mem::take(&mut upper) {
        Some(c.to_ascii_uppercase())
      } else {
        Some(c)
      }
    })
    .collect()
}

#[proc_macro_attribute]
pub fn object(attr: TokenStream, item: TokenStream) -> TokenStream {
  expand(attr, item)
}

#[proc_macro_attribute]
pub fn class(attr: TokenStream, item: TokenStream) -> TokenStream {
  expand(attr, item)
}
