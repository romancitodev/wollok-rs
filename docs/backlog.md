# Backlog de la VM

Lo que falta para que un `.wlk` real (no solo los ejemplos de test) haga algo
útil. Ver `vm-design.md` para el diseño ya decidido; esto es la lista de "lo
próximo a construir", en orden de qué desbloquea qué.

## 1. ~~Constructores (inicializar campos al `new`)~~ — hecho

`NewInstance` ahora corre un constructor sintetizado por clase/objeto (un
método de aridad 0 que evalúa cada expresión de campo y hace `StoreField`,
en orden de declaración) sobre la instancia recién alocada, antes de
devolverla — `ClassTable::ctor`/`compile_ctor` en `wollok-compiler`.
`pepita.saludar()` ya devuelve `"pepita"`, no `Null`.

Sigue faltando: argumentos en `new X(args)` (siguen descartados — no hay
forma de pasarle valores a un campo desde el `new`, solo desde el literal
de su declaración).

## 2. ~~Dispatch nativo sobre valores no-`Object`~~ — mecanismo hecho, stdlib pendiente

`Send` ya no asume `Value::Object`: cuando el receptor es un primitivo,
`vm.rs` lo manda a `wollok_vm::native::dispatch` en vez de al
vtable/inline-cache (que siguen siendo solo para objetos de heap de
verdad). `wollok-vm` define únicamente el _mecanismo_ — un
`native::NativeTable` que mapea `(PrimitiveKind, selector, aridad) →
fn(&mut Vm, Value, &[Value]) -> Value` — sin una sola implementación de
método adentro. Es la misma idea que usan los runtimes de verdad (slots de
CPython, builtins registrados de V8, `rb_define_method` de Ruby): una tabla
de despacho llenada por registro, no un switch central.

Las implementaciones viven en la crate nueva **`wollok-std`**, una función
suelta por método, agrupadas por tipo (`numbers/`, `booleans/`, `strings/`),
registradas todas via `wollok_std::install(&mut vm)` — `main.rs` la llama
una sola vez, justo después de `Vm::new()`. Migrado ahí, tal cual estaba:
aritmética/comparación de `Int` (`+ - * / % < <= > >= == !=`) y
`Bool.negate()`. `==`/`!=` son intencionalmente especiales: comparar contra
un tipo distinto da `false`/`true`, no panic (`5 == "hola"` no explota) —
el resto de los operadores sí panickean con un tipo inválido, porque ahí sí
es un error real. **El resto queda deliberadamente sin implementar — es la
stdlib, y esa parte la escribe Roman:**

- **Int/Float**: `**`, `toString`, y todo lo de `Float` (arranca en cero).
- **Bool**: `toString` (`&&`/`||` ya compilan a jumps, no a `Send`).
- **Str**: todo — `strings/mod.rs` en `wollok-std` está vacío a propósito.
  `+` (concatenación), `==`, `toString`/identidad.

### 2b. Representación de strings — resuelto: tabla aparte + interning real

`Value::Str(StrIdx)` ahora indexa `Vm::strings` (`wollok_vm::strings::StringTable`),
no `Program::strings` — se movió de `Program` (fijo una vez compilado) a
`Vm` (lo que cambia en runtime) porque un método nativo que devuelve un
string nuevo (`toString`, concatenación) necesita un lugar mutable donde
ponerlo, y `Program` ya no lo es en runtime. La tabla interna por
contenido (dos literales `"pepita"`, o un literal y un `toString` con el
mismo texto, comparten `StrIdx`) — quedó la opción "statu quo mejorado" que
ya estaba anotada acá, no la small-string-optimization (más trabajo, no
hacía falta todavía). Sigue siendo unboxed: ningún `HeapObject` ni `Rc<str>`
de por medio, tal como pide el principio de primitivos en `vm-design.md`.

## 3. ~~`console.println`~~ — hecho

`console` es un singleton compilado desde Wollok fuente de verdad
(`wollok-std`'s `console::SRC`, fusionado al `Scope` del usuario en
`compile()`), no algo que el compilador conozca por nombre. Su método
`println(obj)` está declarado `native` (sin cuerpo) en ese fuente, y se
resuelve en runtime por nombre de clase (`NativeTable::register_for_class`),
no por `ClassId` (que no se conoce todavía al momento de registrar el
nativo). Acepta cualquier cantidad de argumentos (`register_variadic_for_class`,
`Arity::Any`), no solo uno, porque la aridad de un selector Wollok es fija
por diseño y no alcanza para expresar variádicos.

De paso se agregó la palabra clave `native` al lenguaje (lexer + AST +
parser, mismo patrón que `abstract`), y se arregló que `parse_object_body`
no soportaba prefijos (`override`/`fallible`/`abstract`/`native`) por usar
`parse_item` en vez de `parse_class_item` — un bug preexistente, no algo
que introdujera esta pieza.

## 4. Reescribir el lexer con despacho por primer carácter

El lexer es el cuello de botella del front-end. Medido el 6 de diciembre de
2026 con `parse_scaling` en `benches/pipeline.rs` (42 copias de
`mensajes.wlk`), después de quitar el clon de `expect_token`:

| Etapa          | Tiempo   | Throughput |
| -------------- | -------- | ---------- |
| Solo lexer     | 17,57 ms | 1,96 MiB/s |
| Lexer + parser | 19,96 ms | 1,73 MiB/s |

El lexer se lleva el 88% del tiempo.

**Causa (deducida del código, no confirmada con perfilador):** para cada
token, `next_token` (`wollok-lexer/src/stream/mod.rs`) prueba en orden
comentario, keywords (25 alternativas una por una), literales, identificador
y puntuación, hasta que una sirve. Son decenas de intentos fallidos por token,
y cada uno construye un `LexerErr`. Costos secundarios: `Token::Ident` y
`Token::Comment` reservan un `String` por token, y los comentarios se guardan
como tokens que después el parser saltea.

Para confirmarlo antes de reescribir: mover `IdentifierParser` antes de
`KeywordParser` en el `alt` y medir.

**Arreglo:** despachar por el primer byte con un `match` (espacio, letra,
dígito, `"`, `/`, puntuación). Una palabra se lee entera y se compara con un
`match` para decidir entre keyword e identificador.

| Opción                 | A favor                                              | En contra                                            |
| ---------------------- | ---------------------------------------------------- | ---------------------------------------------------- |
| A mano (recomendada)   | Estándar, sin dependencias, control total de errores | Más código que logos                                 |
| `logos`                | Muy poco código, DFA generado                        | Dependencia con proc macro, errores menos detallados |
| winnow con `dispatch!` | Conserva los parsers actuales                        | winnow sigue en el medio                             |

Entre la versión a mano y logos la diferencia de velocidad es chica; las dos
deberían sacar al lexer del cuello de botella. Si hay dudas, prototipar logos
y comparar con `lex/42`.

**Hacerlo junto con D3 y D13** (fase F1), que son errores del lexer: el signo
de los números y `5.toString()`. Así no se arreglan dos veces.

**Criterio de salida:** pasan los tests actuales del lexer, `lex/42` mejora
al menos un orden de magnitud y deja de ser la mayor parte de `parse/42`.

## Pila de frames propia (después de F2, antes de F4, closures y `try`)

`run_method` se llama a sí mismo en cada `Send`, así que la profundidad de
Wollok usa la pila de Rust. Medido el 6 de diciembre de 2026 en release: una
recursión de 1000 niveles anda, una de 10000 desborda. Arreglo: pila de frames
en la `Vm` y un solo bucle.

## Recolector de basura (más adelante)

El heap no libera objetos y `write_barrier` está vacío. Hace falta cuando haya
programas que creen muchos objetos.

## 5. Resto (no bloqueante, más lejos)

- Arrays/Sets (`NewArray`/`NewSet` son `todo!()` en el VM).
- Closures (`NewClosure` es `todo!()`).
- `try`/`catch`/`throw` (instrucciones ya reservadas, sin implementar).
- `super` (`SendSuper` es `todo!()`; la linearización de clases con
  `inherits`/`with` tampoco está — hoy una clase hija no ve los métodos de
  la madre salvo que los reimplemente, como en `Dog`/`Animal` de
  `simple.wlk`).
- Imports/módulos reales.

**Ya resuelto, aparte, sin que sea lo de arriba:** cuando `Send` (bytecode o
`Vm::send`) no encuentra el selector en la vtable de la clase del objeto,
cae a un bucket nativo (`native::PrimitiveKind::Object`, implementado en
`wollok-std/src/objects`) antes de panickear — hoy solo trae `toString`
(`"a NombreDeClase"`). Es la pieza mínima para que "cualquier objeto se
pueda representar como string" sin tener que resolver herencia real
primero. **No es** la linearización de `inherits`/`with` de arriba — una
clase que herede de otra sigue sin ver los métodos de la madre; esto es
solo el fallback final, compartido por todo objeto, independiente del
árbol de herencia (que todavía no existe).

De paso quedó `Vm::send(program, receiver, selector, args)` — un `Send`
dinámico (sin inline cache, resuelve por nombre) para que un método nativo
llame hacia atrás a un método de usuario (por ejemplo, para que
`Str.+`/`concat` pueda stringificar un objeto arbitrario con
`vm.send(program, valor, "toString", vec![])`, aunque `Str::concat` hoy
solo maneja `Str + Str`, no cualquier `Value`).
