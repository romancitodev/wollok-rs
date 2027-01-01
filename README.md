# Wollok-rs 🦀

[![License](https://img.shields.io/github/license/romancitodev/wollok-rs)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.100.1+-blue.svg)](https://www.rust-lang.org)

Una implementación de [Wollok](https://www.wollok.org/) en Rust, enfocada en la enseñanza de programación orientada a objetos.

## 📋 Tabla de contenidos

- [🎯 Objetivo](#-objetivo)
- [🚀 Instalación y uso](#-instalación-y-uso)
- [🔍 Cómo funciona por dentro](#-cómo-funciona-por-dentro)
- [✅ Qué funciona](#-qué-funciona)
- [🚧 Qué falta](#-qué-falta)
- [🔥 Progreso](#-progreso)
- [⚡ Rendimiento](#-rendimiento)
- [🏗️ Arquitectura](#️-arquitectura)
- [📚 Documentación](#-documentación)
- [🤖 Uso de LLMs](#-uso-de-llms)
- [🛠️ Desarrollo](#️-desarrollo)
- [🤝 Contribuir](#-contribuir)
- [📜 Licencia](#-licencia)

## 🎯 Objetivo

[Wollok](https://www.wollok.org/) es un lenguaje pensado para enseñar programación orientada a objetos. Esto es mi implementación en Rust: lexer, parser, compilador a bytecode y una máquina virtual propia.

La estoy haciendo para aprender cómo se construye un lenguaje por dentro. Todavía no sirve para reemplazar al Wollok oficial, le falta bastante.

## 🚀 Instalación y uso

Necesitás Rust 1.100.1 o más nuevo ([rustup](https://rustup.rs/)).

```bash
git clone https://github.com/romancitodev/wollok-rs.git
cd wollok-rs
cargo run -- examples/pajaro.wlk
```

Para ver los logs, incluido el AST: `RUST_LOG=debug`.

Un programa que hoy corre:

```wollok
object pepita {
  property energia = 100

  method volar(km) {
    energia = energia - km
  }

  method estaCansada() = energia < 20
}

pepita.volar(45)
console.println("pepita tiene " + pepita.energia().toString() + " de energia")
console.println(pepita.estaCansada())
```

Hay más en [`examples/`](examples/).

## 🔍 Cómo funciona por dentro

```mermaid
flowchart TD
    SRC["Código .wlk"]
    LEX["<b>Lexer</b> (wollok-lexer)<br/>Corta el texto en piezas"]
    PAR["<b>Parser</b> (wollok-ast)<br/>Arma el árbol del programa"]
    COM["<b>Compilador</b> (wollok-compiler)<br/>Registra clases y objetos<br/>y genera las instrucciones"]
    VM["<b>VM</b> (wollok-vm)<br/>Ejecuta las instrucciones<br/>y resuelve cada mensaje"]
    OUT["Salida"]
    STD["<b>Biblioteca base</b> (wollok-std)<br/>core.wlk y métodos nativos en Rust"]

    SRC --> LEX
    LEX -->|tokens| PAR
    PAR -->|AST| COM
    COM -->|bytecode| VM
    VM --> OUT
    STD -.->|core.wlk y firmas nativas| COM
    STD -.->|métodos nativos| VM
```

## ✅ Qué funciona

El compilador pasa el AST a bytecode y la VM lo ejecuta. Hoy se puede usar:

- `object` y `class`, con atributos (`const`, `let`) y métodos, en bloque o con `=`
- `property` y `const property`, que generan el getter y el setter (o solo el getter)
- herencia con `inherits`: la clase hija hereda atributos y métodos, y `override` se chequea al compilar
- `new`, que inicializa los atributos con los valores de su declaración y después llama a `initialize`
- argumentos en `new`: posicionales (`new Punto(1, 2)`, van a `initialize`) o con nombre (`new Punto(x = 1)`, asignan atributos)
- variables locales, asignaciones, `return`, `if` / `else`
- `self` y envío de mensajes, operadores incluidos
- `&&` y `||` con cortocircuito
- arrays literales como `[1, 2, 3]`, con `add` y `toString`
- `console.println`, con cualquier cantidad de argumentos

La biblioteca base está declarada en [`core.wlk`](crates/wollok-std/src/core.wlk) y los métodos nativos están escritos en Rust:

| Clase     | Métodos                                              |
| --------- | ---------------------------------------------------- |
| `Object`  | `toString`                                           |
| `Number`  | `+ - * / % < <= > >= == !=`, `toString` (solo enteros) |
| `Boolean` | `negate`, `toString`                                 |
| `String`  | `+`                                                  |
| `Array`   | `add`, `toString`                                    |

Cada método nativo es una función de Rust con un atributo. La macro (`wollok-macros`) la registra, cuenta los argumentos y convierte los valores:

```rust
#[wollok::class("Boolean")]
impl Boolean {
  #[method]
  fn negate(this: bool) -> bool {
    !this
  }
}
```

Si `core.wlk` declara un `native method` sin implementación, el programa no compila.

## 🚧 Qué falta

El parser reconoce más cosas de las que el compilador sabe ejecutar. Esto es lo que falta:

- `super` y mixins (`with`)
- closures
- sets (`#{1, 2, 3}` se parsea y no compila)
- `try` / `catch` / `throw`
- operaciones con decimales
- imports, tests de Wollok, REPL
- recolector de basura: por ahora no se libera memoria
- recursión profunda: cada mensaje usa la pila de Rust, 1000 niveles andan y 10000 la desbordan

El detalle está en [`docs/backlog.md`](docs/backlog.md).

## 🔥 Progreso

**Agosto de 2025.** Lexer y primeras versiones del parser. CI con tests, clippy y formato.

**Septiembre de 2026.** Terminé de cubrir la sintaxis en el parser. Armé la VM (heap, inline cache de 4 entradas, intérprete), el compilador, `console` y los primeros benchmarks.

**Diciembre de 2026.** Arrays, `core.wlk` como biblioteca base, operadores como nombres de método y varios arreglos en el lexer y el parser. El compilador ya no necesita una VM para compilar. Los métodos nativos ahora se registran por clase, se enlazan al compilar y se escriben con una proc macro. Reescribí el lexer a mano, sin winnow: sigue leyendo después de un error y es unas 100 veces más rápido (ver [rendimiento](#-rendimiento)).

Después trabajé en la herencia y en la construcción de objetos: `initialize`, argumentos posicionales y con nombre en `new`, y el error de compilación cuando un `override` no tiene método en la madre. Los campos que vienen en el `new` se pasan al constructor con una máscara de bits, así el default de cada campo solo se evalúa si nadie lo dio. Falta `super`.

Algunas decisiones que tomé en el camino:

- Números, booleanos y strings no son objetos del heap. Viajan sin boxing y sus métodos se buscan en una tabla nativa.
- La biblioteca estándar vive en su propia crate, así agregar un método no implica tocar el intérprete.
- Cada envío de mensaje a un objeto tiene su cache, para no buscar el método de nuevo cada vez.

## ⚡ Rendimiento

Comparé contra `wollok run` (wollok-ts) con dos programas chicos, escritos en cada dialecto ([`bench/`](bench/)). Medido en septiembre de 2026 con `hyperfine`, proceso completo:

| Programa                       | wollok-rs | wollok-ts |
| ------------------------------ | --------- | --------- |
| `aritmetica` (30 mensajes)     | ~14 ms    | ~1,2 s    |
| `mensajes` (30 mensajes cruzados) | ~14 ms | ~1,2 s    |

No es una comparación justa. Casi todo ese segundo es Node arrancando, y wollok-ts implementa el lenguaje completo mientras que esto implementa una parte. Por ahora mide cuánto tarda en arrancar cada uno.

Los benchmarks sí me sirvieron para encontrar problemas propios. El lexer capturaba un backtrace entero cada vez que un intento de match fallaba, que en un parser con backtracking pasa todo el tiempo. Arreglarlo lo hizo unas 36 veces más rápido.

### Lexer y parser

Después reescribí el lexer a mano (antes usaba [winnow](https://github.com/winnow-rs/winnow)) y perfilé el parser con `cargo flamegraph`. Medí con [criterion](https://github.com/bheisler/criterion.rs) (`benches/pipeline.rs`) sobre las fixtures `mensajes` y `optional` repetidas 42 veces (36 KB y 29 KB):

| Etapa                 | Antes (winnow)         | Ahora                      |
| --------------------- | ---------------------- | -------------------------- |
| Lexer, `mensajes` ×42 | 21,9 ms (1,6 MiB/s)    | ~0,21 ms (~160 MiB/s)      |
| Lexer, `optional` ×42 | 23,0 ms (1,2 MiB/s)    | ~0,22 ms (~125 MiB/s)      |
| Parser, `mensajes` ×42 | más de 22 ms          | ~1,6 ms (~21 MiB/s)        |
| Parser, `optional` ×42 | más de 22 ms          | ~1,6 ms (~17 MiB/s)        |

El lexer quedó unas 100 veces más rápido. "Parser" incluye al lexer, porque el benchmark mide texto a AST: con winnow solo el lexer ya tardaba esos 22 ms, así que el parseo completo costaba más que eso. De ahí en adelante, la mejora del parser en sí (de ~3,4 ms a ~1,6 ms) es la que se puede medir limpia.

Lo que explicó cada salto:

- **Lexer a mano.** Despacha por el primer carácter y lee la palabra entera antes de clasificarla, en vez de probar un parser tras otro. Además, el texto de los comentarios dejó de copiarse: los tokens no llevan texto, se corta del fuente con el span. Esto último fue lo que más pesó, porque las fixtures tienen muchos comentarios.
- **Mensajes de error perezosos.** El parser armaba dos `format!` (uno con `Debug` del token) en cada llamada a `expect_match` y `expect_token`, antes de saber si había error. El flamegraph los mostró en el 43 % del tiempo de parseo. Construirlos solo al fallar bajó el parseo casi a la mitad.
- **Mirar el siguiente token sin clonarlo.** Ganó poco (entre 1 y 6 %).

Lo que **no** importó: el backtracking del parser (`optional`), las alocaciones de nombres y `tracing`. Hoy el lexer es alrededor del 20 % del parseo y lo que más pesa es el asignador de memoria, por los `Box` y `Vec` del AST.

Son números de una sola máquina (Windows) y varían entre un 15 y un 30 % de una sesión a otra, así que tomalos como órdenes de magnitud. Para repetirlos:

```bash
cargo bench --bench pipeline -- 'parse_scaling/(lex|parse)'
```

## 🏗️ Arquitectura

```
crates/
├── wollok-lexer/     texto a tokens
├── wollok-ast/       tokens a AST
├── wollok-common/    tipos compartidos
├── wollok-compiler/  AST a bytecode
├── wollok-vm/        heap, dispatch e intérprete
├── wollok-std/       biblioteca base
├── wollok-macros/    proc macros de la biblioteca base
└── wollok-cli/
src/                  el ejecutable
```

## 📚 Documentación

Sobre el diseño:

- [Arquitectura](docs/arquitectura.md)
- [Cómo funcionan el compilador y la VM](docs/compilador-y-vm.md)
- [Diseño de la VM](docs/vm-design.md)
- [Diseño del core](docs/diseno-core.md) y [guía de `core.wlk`](docs/core-wlk.md)
- [Informe sobre la API de la stdlib](docs/research/informe-stdlib-api.md)

Sobre el lenguaje (algunas páginas describen cosas que todavía no están implementadas): [básicos](docs/basics.md), [objetos](docs/objects.md), [colecciones](docs/collections.md), [expresiones](docs/expressions.md), [avanzado](docs/advanced.md), [comparación con Wollok](docs/comparison.md).

## 🤖 Uso de LLMs

Usé LLMs como guía, para buscar documentación y como consultoría, con el objetivo de aprender lo necesario para seguir el proyecto por mi cuenta. Parte de ese material quedó en [`docs/`](docs/).

La excepción es una refactorización temprana del parser, de agosto de 2025, hecha con el agente de GitHub Copilot ([#2](https://github.com/romancitodev/wollok-rs/pull/2)).

## 🛠️ Desarrollo

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt
```

Con [`just`](https://github.com/casey/just), `just workspace` corre los tests con `cargo nextest`.

## 🤝 Contribuir

1. Hacé un fork del proyecto
2. Creá una rama (`git checkout -b feature/mi-cambio`)
3. Commiteá tus cambios
4. Abrí un Pull Request

## 📜 Licencia

Ver [LICENSE](LICENSE).
