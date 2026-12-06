#set document(title: "wollok-rs: arranque de las fases 0 y 1")
#set page(paper: "a4", margin: 2cm, numbering: "1")
#set text(lang: "es", size: 10.5pt)
#set heading(numbering: "1.")
#show raw.where(block: true): it => block(fill: luma(245), inset: 8pt, radius: 3pt, width: 100%, it)
#show table: set text(size: 9.5pt)

#align(center)[
  #text(size: 18pt, weight: "bold")[wollok-rs: cómo arrancar las fases 0 y 1] \
  #text(size: 10pt)[2 de diciembre de 2026 · basado en el informe de la stdlib (sección 8.3 y 9)]
]

= Objetivo

Dejar el repo en verde (F0) y eliminar los fallos silenciosos y el parseo cuadrático (F1), antes de tocar la arquitectura (F2 en adelante). Todo esto es trabajo sobre el código actual, sin decisiones de diseño pendientes.

#table(
  columns: (auto, 1fr, 1fr),
  stroke: 0.5pt + luma(180),
  [*Fase*], [*Contenido*], [*Criterio de salida*],
  [F0], [Corregir D1 y D16; commitear lo pendiente en etapas], [Tests, clippy y todos los ejemplos en verde],
  [F1], [D4, D2, D3, D13, D14, D15], [Duplicar el tamaño duplica el tiempo; ningún error silencioso],
)

= Fase 0: recuperar el estado verde

== Punto de partida

Hay cambios sin commitear en `wollok-compiler`, `wollok-std`, `wollok-vm`, `docs/` y `justfile`, más `crates/wollok-std/src/arrays/` y `examples/arr.wlk` sin versionar. D1 (las clases no recolectan campos) rompe 4 tests y 5 programas que andaban en `HEAD`.

== Pasos

+ *Medir la línea base.* `just workspace`, `cargo clippy --workspace --all-targets -- -D warnings` y correr cada `examples/*.wlk`. Anotar qué falla; debe coincidir con D1 y D16.
+ *D1.* En `crates/wollok-compiler/src/lib.rs`, `collect_classes_into`: reemplazar `filter_map(|_| None)` por la recolección de `Const`, `Let` y `Property` (código en `docs/core-wlk.md`, paso 0).
+ *D16.* Borrar `collect_classes`, `ClassesAndGlobals` y la línea comentada que la llamaba.
+ *Verificar.* Repetir el paso 1. Todo debe pasar.
+ *Commitear por etapas* (ver abajo).

== Commits

Un commit por etapa, en inglés, con gitmoji y mensaje en archivo temporal (`git commit -F`), firmado.

#table(
  columns: (auto, 1fr),
  stroke: 0.5pt + luma(180),
  [*Orden*], [*Mensaje y alcance*],
  [1], [`🐛 fix(compiler): collect fields in collect_classes_into` (D1)],
  [2], [`🔥 chore(compiler): remove dead collect_classes` (D16)],
  [3], [`✨ feat(std): add Array natives` (`arrays/`, `bytecode.rs`, `heap.rs`, `vm.rs`, `examples/arr.wlk`)],
  [4], [`📝 docs: add architecture, core.wlk guide and stdlib report` (`docs/`, `justfile`)],
)

Si los cambios de `vm.rs`, `heap.rs` y `bytecode.rs` no pertenecen al soporte de arrays, separarlos en su propio commit. Revisar `git diff` de cada archivo antes de agrupar. `report-18-09-2026.txt` se deja fuera o se agrega a `.gitignore`.

== Salida de F0

- `just workspace` y clippy con `-D warnings` en verde.
- Todos los ejemplos corren (`example.wlk` queda fuera: usa literal de conjunto, no soportado).
- `git status` limpio.

= Fase 1: front-end sin fallos silenciosos

El orden va de lo medible y sin cambio de comportamiento a lo que cambia semántica.

== 1. Benches primero

Antes de tocar el parser, dejar la medición para poder demostrar la mejora.

- Agregar a `benches/pipeline.rs` un grupo de escalado del parser con al menos tres tamaños (el fixture `mensajes.wlk` concatenado 1, 12 y 42 veces; el informe usa 122).
- Registrar la línea base. Esperable: exponente cercano a 1,7 a 1,9.

Commit: `✅ test(bench): add parser scaling bench`.

== 2. D4: parser casi cuadrático

*Causa* (probable, no confirmada con perfilador): `expect_token` (`crates/wollok-ast/src/source.rs:160`) hace `self.clone()` en cada llamada, y `Ast` contiene toda la cola de tokens; `optional` (línea 216) clona `self.tokens` en cada intento. Son O(n) llamadas con copia O(n).

*Arreglo:*

- `expect_token`: no clonar. Hacer `peek_expect`, comparar, y recién ahí consumir con `expect_match`; el checkpoint solo sirve para el mensaje de error, que se construye de lo que ya se mira.
- `optional`: reemplazar el clon de la cola por un índice. Cambiar `tokens: VecDeque<SpannedToken>` por un `Vec` más un cursor `pos`, de modo que el checkpoint sea `(pos, last_offset)`, dos enteros.

*Prueba:* los tests existentes del parser (hay uno de rollback en `source.rs:370`) deben seguir en verde; sumar uno que verifique que `optional` restaura el cursor tras un fallo anidado.

*Criterio:* el bench del paso 1 pasa a exponente cercano a 1,0. Si queda por encima de 1,2, perfilar el lexer (cuesta cerca de 1 µs por byte según el informe) antes de seguir.

Commit: `⚡ perf(ast): replace token queue cloning with a cursor`.

== 3. D2: error léxico produce programa vacío

*Causa:* `Ast::new` usa `collect_deque().unwrap_or_else(|_| VecDeque::new())` (`source.rs`, `new`).

*Arreglo:* propagar el error. `Scope::from_tokens` (`crates/wollok-ast/src/ast.rs:50`) pasa a devolver `Result`, con el error léxico (posición y mensaje; ya se usa `ariadne` para los de parseo). `main.rs` lo imprime y sale con código distinto de cero.

*Prueba:* un archivo con un carácter no reconocido (`@`) debe producir error y código de salida 1, no un programa vacío con 0. Es el mismo test que protege `core.wlk` (el `assert!(checked > 0)` del test de enlazado deja de ser necesario como parche).

Commit: `🐛 fix(lexer): surface lexical errors instead of an empty program`.

== 4. D15 y D14: `main.rs`

- *D15:* `Scope::from_tokens(&path, ...)` recibe el contenido del archivo como nombre. Pasar el nombre real (`file`) o, si el parámetro `base` es el texto fuente, renombrarlo para que no engañe.
- *D14:* `Err(err) => eprintln!(...)` termina con 0. Devolver `ExitCode::FAILURE` ante error de compilación (y ante el de D2). Los errores de parseo hoy son `panic!` desde `error_build`; el código 101 de un panic es aceptable por ahora, el cambio de fondo es F3.

*Prueba:* test de integración en `tests/` que ejecute el binario con un archivo inválido y compruebe `status != 0`.

Commit: `🐛 fix(cli): exit non-zero on compile errors and pass the real file name`.

== 5. D3 y D13: signo y mensajes a literales

*Causa de D3:* el lexer consume el signo como parte del número (`crates/wollok-lexer/src/parsers/literals/numbers.rs:19`, `opt(one_of(['+', '-']))`). Así `a-1` lexea `a` seguido del literal `-1`, sin operador, y `const b = a-1` deja `b` igual a `a`.

*Arreglo:* el literal no lleva signo. El lexer emite solo dígitos; el signo vuelve a ser `Punctuation::Minus`. En `parsers/expressions.rs` agregar el menos unario como prefijo (compila a `0 - x` o a un `neg` si ya existe el nativo). Esto además resuelve `-x`, que hoy no parsea.

*Causa de D13:* `5.toString()` no parsea. Revisar si el lexer toma `5.` como inicio de decimal; el literal numérico debe exigir un dígito después del punto (`5.0`), y dejar `5.` + identificador como acceso a miembro.

*Pruebas:* `a-1`, `a - 1`, `-x`, `- 1`, `5.toString()`, `5.5` y `1.0.toString()`, con el resultado esperado de cada uno. Correr todos los ejemplos otra vez.

Commit: `🐛 fix(lexer): lex numbers without sign and add unary minus` y `🐛 fix(parser): allow messages to numeric literals`.

== Salida de F1

- El bench de escalado muestra crecimiento lineal (duplicar tamaño, duplicar tiempo).
- Un carácter inválido, un error de compilación y un error de parseo devuelven código distinto de cero.
- `a-1`, `-x` y `5.toString()` dan el resultado correcto.
- Tests, clippy y ejemplos siguen en verde.

= Riesgos

- *Cambiar `from_tokens` a `Result`* toca a los llamadores: `main.rs`, los benches y los tests del parser. Hacerlo en un solo commit para no dejar el árbol sin compilar.
- *Quitar el signo del lexer* puede romper tests del lexer que esperan `Literal::Integer(-1)`. Actualizarlos en el mismo commit.
- *D4 sigue siendo hipótesis* hasta que el bench lo confirme; si el exponente no baja, la causa está en otro lado (lexer o `peek`).

= Qué queda para después

D5 (herencia ignorada), D6 a D12, D17 y D18 no entran. F2 empieza cuando F0 y F1 cumplan sus criterios de salida; antes hay que escribir la ADR de dialecto (`Array` o `List`, `let` o `var`).
