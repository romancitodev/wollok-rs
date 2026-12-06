# Cómo arrancar con `core.wlk`

Guía para la primera versión de la biblioteca base declarada en Wollok. El
diagnóstico y el diseño de fondo están en el
[informe de la stdlib](research/informe-stdlib-api.md) (sección 7); los
diagramas, en [arquitectura.md](arquitectura.md).

Estado al 30 de noviembre de 2026: `core.wlk` todavía no existe en el repo. Los
pasos 0 a 3 se probaron en una copia del árbol de trabajo: pasan los tests del
workspace y corren los ejemplos, salvo `example.wlk`, que usa un literal de
conjunto (no soportado).

## Idea

`core.wlk` es la declaración de la API: qué clases existen y qué métodos tienen.
`wollok-std` aporta la implementación en Rust de cada `native method`. Un test
cruza las dos listas.

La primera versión reutiliza el mecanismo actual (`builtin_sources`). No
requiere cambiar la VM ni el despacho.

## Qué acepta hoy el front-end

Probado con el binario del árbol de trabajo.

| Construcción                              | Resultado                                  |
| ----------------------------------------- | ------------------------------------------ |
| `class A {}`, `abstract class A {}`       | Parsea                                     |
| `native method nombre(a, b)`              | Parsea                                     |
| `class B inherits A {}`                   | Parsea, la herencia se ignora (D5)         |
| `//` y `/** */`, finales de línea CRLF    | Funciona                                   |
| `native method +(other)`, `==(other)`     | **Error de parseo**                        |
| `native method assert(v)` (palabra clave) | **Error de parseo**                        |
| `object b inherits A {}`                  | **Error de parseo**                        |
| `mixin M {}` en el nivel superior         | **Error de compilación**                   |
| `@Anotacion`                              | **Programa vacío sin error** (D2)          |

Consecuencia: los operadores no se pueden declarar todavía, y el `lang.wlk`
oficial no se puede usar como punto de partida.

## Paso 0: recuperar el estado verde

En `crates/wollok-compiler/src/lib.rs`, `collect_classes_into` no recolecta
campos (D1). Reemplazar la línea del `filter_map(|_| None)`:

```rust
let fields = item
  .body()
  .iter()
  .filter_map(|member| match member {
    Item::Const(c) => Some(c.name.clone()),
    Item::Let(l) => Some(l.name.clone()),
    Item::Property(p) => Some(p.name.clone()),
    _ => None,
  })
  .collect();
```

Después borrar `collect_classes`, `ClassesAndGlobals` y la línea comentada que
la llamaba (D16).

## Paso 1: escribir `core.wlk`

Archivo nuevo: `crates/wollok-std/src/core.wlk`. Regla: **solo se declara lo que
tiene implementación**.

```wollok
// Biblioteca base de wollok-rs: solo declara lo que hoy tiene implementación.

class Object {
  native method toString()
}

class Number {
  native method toString()
}

class Boolean {
  native method negate()
  native method toString()
}

// `+` pendiente: el parser no admite operadores como nombre de método.
class String {}

class Array {
  native method add(element)
  native method toString()
}

object console {
  native method println(obj)
}
```

Qué efecto tiene cada declaración hoy:

- `console` y `Array` se usan en ejecución: sus nativos se resuelven por nombre
  de clase.
- `Object`, `Number`, `Boolean` y `String` solo sirven al test de enlazado. Los
  primitivos siguen despachando por `PrimitiveKind`.
- Esos nombres quedan reservados: un programa que declare `class Number`
  recibirá `duplicate class`.

## Paso 2: conectarlo

`crates/wollok-std/src/lib.rs`:

```rust
pub const CORE: &str = include_str!("core.wlk");

pub fn install(vm: &mut Vm) {
  vm.builtin_sources.push(CORE);
  // ...los install existentes
}
```

Y quitar lo que `core.wlk` reemplaza:

- `console/mod.rs`: la constante `SRC` y `vm.builtin_sources.push(SRC)`.
- `arrays/mod.rs`: los dos `vm.builtin_classes.push(...)`. `Set` no se declara
  porque no tiene nada implementado.
- Sin usuarios de `builtin_classes`, se pueden borrar el campo en `Vm` y su
  bucle en `compile`.

## Paso 3: test de enlazado

En `crates/wollok-std/Cargo.toml`:

```toml
[dev-dependencies]
wollok-ast.path = "../wollok-ast"
wollok-lexer.path = "../wollok-lexer"
```

Archivo nuevo `crates/wollok-std/tests/link.rs`:

```rust
//! Enlazado: todo `native method` de `core.wlk` tiene su función registrada.

use wollok_ast::{
  ast::{Scope, Stmt},
  item::{Item, Prefix},
};
use wollok_lexer::lexer::TokenStream;
use wollok_vm::{native::PrimitiveKind, vm::Vm};

#[test]
fn every_native_in_core_is_registered() {
  let mut vm = Vm::new();
  wollok_std::install(&mut vm);
  let src = wollok_std::CORE;
  let scope = Scope::from_tokens(src, TokenStream::new(src));

  let mut checked = 0;
  let mut missing = Vec::new();
  for stmt in scope.iter() {
    let (class, body) = match stmt {
      Stmt::Item(Item::Class(c)) => (&c.name, &c.body),
      Stmt::Item(Item::Object(o)) => (&o.name, &o.body),
      other => panic!("core.wlk solo admite class/object, hay: {other:?}"),
    };
    // Los primitivos se registran por `PrimitiveKind`, el resto por nombre.
    let kind = match class.as_str() {
      "Object" => Some(PrimitiveKind::Object),
      "Number" => Some(PrimitiveKind::Int),
      "Boolean" => Some(PrimitiveKind::Bool),
      "String" => Some(PrimitiveKind::Str),
      _ => None,
    };
    for item in body {
      let Item::PrefixedMethod(m) = item else { continue };
      if m.prefix != Prefix::Native {
        continue;
      }
      let name = &m.method.signature.ident;
      let arity = u8::try_from(m.method.signature.params.len()).unwrap();
      let found = match kind {
        Some(kind) => vm.natives.lookup(kind, name, arity),
        None => vm.natives.lookup_class(class, name, arity),
      };
      checked += 1;
      if found.is_none() {
        missing.push(format!("{class}.{name}/{arity}"));
      }
    }
  }
  // Un error léxico hoy produce un scope vacío (D2): sin esto el test pasaría.
  assert!(checked > 0, "core.wlk no declaró ningún nativo");
  assert!(missing.is_empty(), "sin implementación: {missing:?}");
}
```

Límites conocidos del test:

- Verifica un solo sentido. Un registro sin declaración (por ejemplo `Int.+`) no
  se detecta; para eso `NativeTable` tiene que exponer sus entradas. Agregarlo
  después del paso 4.
- La aridad de `console.println` es variádica, así que acepta cualquier firma.

## Paso 4: operadores en las firmas

`parse_method_signature` (`crates/wollok-ast/src/parsers/items.rs`) solo acepta
identificadores. Hay que aceptar también los tokens de operador binario. Con eso
se pueden declarar `+ - * / % < <= > >= == !=` y activar el sentido inverso del
test.

## Qué sigue

| Trabajo                                            | Fase del informe |
| -------------------------------------------------- | ---------------- |
| Parser cuadrático y errores silenciosos            | F1               |
| `compile` sin `&mut Vm`, un solo despacho          | F2               |
| Errores como excepciones, enlazador en el arranque | F3               |
| Herencia (para que `Object` sea la raíz de verdad) | F4               |
| `core.wlk` precompilado con `build.rs`             | F7               |

Conviene arreglar el parser (D4) antes de que `core.wlk` crezca: se parsea en
cada ejecución y hoy el costo es casi cuadrático.

## Decisión pendiente: dialecto

El informe remite a una sección 7.5 sobre esta decisión, pero esa sección no
está en el documento. Hay que resolverla antes de F3:

| Tema           | Hoy en wollok-rs               | Wollok oficial | Propuesta          |
| -------------- | ------------------------------ | -------------- | ------------------ |
| Lista          | `Array`                        | `List`         | Usar `List`        |
| Otros nombres  | `Number`, `String` (esta guía) | Iguales        | Mantener           |
| Variables      | `let`                          | `var`          | Definir en una ADR |
| Errores        | `fallible`, `try`              | `Exception`    | Definir en una ADR |

El cambio de `Array` a `List` va en un commit aparte: también afecta el nombre
que busca `compile_array`.
