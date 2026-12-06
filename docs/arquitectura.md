# Arquitectura de wollok-rs

Diagramas del sistema actual y del objetivo. Las decisiones de la VM están en
[vm-design.md](vm-design.md) y el diagnóstico en el
[informe de la stdlib](research/informe-stdlib-api.md).

## Convenciones

- **Modelo:** [C4](https://c4model.com/), de afuera hacia adentro: contexto,
  contenedores, componentes y código. Se suman diagramas de secuencia o de flujo
  cuando importa el orden.
- **Notación:** Mermaid. GitHub lo renderiza sin instalar nada y los cambios se
  revisan en el mismo PR que el código.
- **Actual y objetivo van separados.** Un diagrama marcado "actual" solo muestra
  lo que existe en el código.
- **Un diagrama responde una pregunta.** Si necesita más de unos 12 nodos,
  dividirlo.
- **Flechas etiquetadas** cuando la relación no es obvia. En los grafos de
  dependencias, `A --> B` significa "A depende de B".
- **Mantenimiento:** el PR que cambia una dependencia entre crates o el flujo de
  ejecución actualiza su diagrama.
- **Decisiones:** cada una que cambie un diagrama se registra como ADR en
  `docs/adr/NNNN-titulo.md` con contexto, decisión y consecuencias.

Los diagramas "actual" reflejan el árbol de trabajo del 30 de noviembre de 2026,
con cambios sin commitear.

## 1. Contexto (actual)

```mermaid
flowchart LR
  dev["Persona que programa en Wollok"]
  sys["wollok-rs<br/>intérprete de línea de comandos"]
  file[("Archivo .wlk")]
  out["Terminal"]

  dev -->|escribe| file
  dev -->|ejecuta| sys
  sys -->|lee| file
  sys -->|imprime resultados y errores| out
```

El sistema es un único binario, así que el nivel de contenedores de C4 tiene un
solo elemento. El siguiente nivel útil son las crates.

## 2. Componentes: dependencias entre crates (actual)

```mermaid
flowchart TD
  bin["wollok_rs<br/>binario"]
  std["wollok-std<br/>métodos nativos"]
  comp["wollok-compiler<br/>AST a bytecode"]
  ast["wollok-ast<br/>parser"]
  lex["wollok-lexer<br/>tokens"]
  common["wollok-common<br/>operadores"]
  vm["wollok-vm<br/>bytecode, heap, despacho"]

  bin --> std
  bin --> comp
  bin --> ast
  bin --> lex
  bin --> vm
  std --> vm
  comp --> ast
  comp --> lex
  comp --> common
  comp --> vm
  ast --> lex
  ast --> common
```

Se omiten la dependencia declarada `wollok_rs --> wollok-common` y la crate
`wollok-cli`, un binario residual (D18).

## 3. Ejecución de un programa (actual)

```mermaid
sequenceDiagram
  participant M as main.rs
  participant A as lexer y parser
  participant V as Vm
  participant S as wollok-std
  participant C as compiler

  M->>A: Scope from_tokens(fuente del usuario)
  A-->>M: Scope
  M->>V: new()
  M->>S: install(vm)
  S->>V: registra nativos, builtin_sources y builtin_classes
  M->>C: compile(scope, vm)
  C->>A: parsea builtin_sources
  C->>V: escribe strings, caches y globals
  C-->>M: Program y main
  M->>V: run_method(program, main)
  V-->>M: valor final
```

El paso "escribe strings, caches y globals" es el acoplamiento A1 del informe:
`Program` no es autocontenido.

## 4. Envío de un mensaje (actual)

```mermaid
flowchart TD
  send["Send(selector, aridad, cache)"] --> kind{"¿Receptor es objeto?"}
  kind -->|no| prim["native dispatch<br/>por PrimitiveKind"]
  kind -->|sí| cache{"¿Clase en inline cache?"}
  cache -->|sí| run["Ejecutar bytecode"]
  cache -->|no| vtable{"¿Está en la vtable?"}
  vtable -->|sí| store["Guardar en cache"] --> run
  vtable -->|no| byclass{"¿Nativo por nombre de clase?"}
  byclass -->|sí| native["Llamar función Rust"]
  byclass -->|no| fallback{"¿Nativo genérico de Object?"}
  fallback -->|sí| native
  fallback -->|no| fail["panic: does not understand"]
  prim -->|encontrado| native
  prim -->|no encontrado| fail
```

Los nativos nunca llegan a la inline cache.

## 5. Código: datos de la VM (actual)

```mermaid
classDiagram
  class Vm {
    heap
    caches
    globals
    strings
    natives
    builtin_sources
    builtin_classes
  }
  class Program {
    classes
    methods
    selectors
    consts
  }
  class Value {
    <<enumeration>>
    Null
    Bool
    Int
    Float
    Str
    Object
  }
  Vm *-- Heap
  Vm *-- InlineCacheTable
  Vm *-- StringTable
  Vm *-- NativeTable
  Program *-- ClassTable
  Program *-- SelectorTable
  Vm ..> Program : ejecuta
  Heap o-- Value : campos de objetos
```

## 6. Objetivo: declarar, implementar, enlazar

Propuesta de la sección 7 del informe. **Todavía no existe.**

```mermaid
flowchart TD
  core["core.wlk<br/>declaración"]
  tables["wollok-std<br/>tablas nativas"]
  image["Imagen del core<br/>clases, métodos, constantes"]
  link{"Enlazador<br/>nombres y aridades"}
  user["Compilar programa<br/>contra la imagen"]
  run["Vm ejecuta"]
  err["Error de enlazado"]

  core -->|se compila| image
  image --> link
  tables --> link
  link -->|falta, sobra o no coincide| err
  link -->|correcto| user
  user --> run
```

Cambios respecto de lo actual:

| Hoy                                          | Objetivo                             | Fase |
| -------------------------------------------- | ------------------------------------ | ---- |
| `compile` recibe `&mut Vm`                   | Imagen autocontenida                 | F2   |
| Dos rutas de despacho y tablas por nombre    | Una tabla por clase con `ClassId`    | F2   |
| Nativo devuelve `Value` y hace `panic!`      | Devuelve valor o excepción           | F3   |
| Core parseado en cada ejecución              | Imagen generada en `build.rs`        | F7   |

El primer incremento hacia este diseño está en [core-wlk.md](core-wlk.md).

## Cómo seguir

1. Revisar los diagramas 1 a 5 contra el código y corregir lo que no coincida.
2. Escribir la primera ADR: dialecto y nombres de la biblioteca.
3. Antes de empezar F2, detallar el objetivo con un diagrama de componentes de
   la imagen y una secuencia del enlazado, y registrar la ADR del despacho.
4. Pasar a Structurizr DSL solo si mantener varias vistas a mano empieza a
   generar inconsistencias.
