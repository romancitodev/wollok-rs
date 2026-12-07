use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Attribute, Ident, ImplItem, ItemImpl, LitStr, Meta};

#[proc_macro_attribute]
pub fn object(attr: TokenStream, item: TokenStream) -> TokenStream {
  class(attr, item)
}

#[proc_macro_attribute]
pub fn class(attr: TokenStream, item: TokenStream) -> TokenStream {
  expand(attr.into(), item.into())
    .unwrap_or_else(syn::Error::into_compile_error)
    .into()
}

fn expand(attr: TokenStream2, item: TokenStream2) -> syn::Result<TokenStream2> {
  let class: LitStr = syn::parse2(attr)?;
  let mut block: ItemImpl = syn::parse2(item)?;
  let mut registrations = Vec::new();

  for item in &mut block.items {
    let ImplItem::Fn(method) = item else { continue };
    let ident = method.sig.ident.clone();

    if let Some(attr) = take_attr(&mut method.attrs, "variadic") {
      let name = wollok_name(&attr, &ident)?;
      registrations.push(quote! {
        natives.register_variadic(#class, #name, Self::#ident);
      });
    }

    if let Some(attr) = take_attr(&mut method.attrs, "method") {
      let name = wollok_name(&attr, &ident)?;
      // vm, program and this come first
      let arity = method
        .sig
        .inputs
        .len()
        .checked_sub(3)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(|| syn::Error::new_spanned(&method.sig, "expected (vm, program, this, ...)"))?;
      let args = (0..usize::from(arity)).map(syn::Index::from);
      registrations.push(quote! {
        natives.register(#class, #name, #arity, |vm, program, this, args| {
          use ::wollok_vm::native::{FromValue, IntoValue};
          let result = Self::#ident(
            vm,
            program,
            FromValue::from_value(this)
            #(, FromValue::from_value(args[#args]))*
          );
          IntoValue::into_value(result, vm)
        });
      });
    }
  }

  let ty = &block.self_ty;
  Ok(quote! {
    #block

    impl #ty {
      pub fn install(natives: &mut ::wollok_vm::native::NativeTable) {
        #( #registrations )*
      }
    }
  })
}

fn take_attr(attrs: &mut Vec<Attribute>, name: &str) -> Option<Attribute> {
  let index = attrs.iter().position(|attr| attr.path().is_ident(name))?;
  Some(attrs.remove(index))
}

/// `name = "..."` if given, otherwise the function name in camel case.
fn wollok_name(attr: &Attribute, ident: &Ident) -> syn::Result<String> {
  let mut name = camel_case(&ident.to_string());
  if let Meta::List(_) = attr.meta {
    attr.parse_nested_meta(|meta| {
      if !meta.path.is_ident("name") {
        return Err(meta.error("expected `name`"));
      }
      name = meta.value()?.parse::<LitStr>()?.value();
      Ok(())
    })?;
  }
  Ok(name)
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
