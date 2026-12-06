# Carga de la biblioteca estándar y API nativa en wollok-rs

_Informe técnico de investigación. 29 de noviembre de 2026. Base analizada: commit `25a6988` (`main`) y los cambios sin commitear del árbol de trabajo._

> **Resumen.** Se estudia cuánto cuesta cargar las clases y métodos nativos en cada ejecución de wollok-rs, cómo resuelven el mismo problema otros runtimes y qué falta en la API. El registro de nativos es despreciable: entre 13 y 19 µs, más unos 80 µs para parsear el único fuente builtin, sobre un proceso de unos 10 ms. La preocupación sí es válida a futuro, porque el tiempo de parseo crece de forma casi cuadrática: 0,85 ms para 862 B y 2,83 s para 105 KB, el tamaño de `lang.wlk` oficial. La causa probable es una copia completa de la cola de tokens en cada `expect_token`. En arquitectura, el problema principal es que hay cuatro vías de registro sin una etapa de enlazado, y que el compilador depende del estado mutable de la VM, lo que impide precompilar la biblioteca. La cobertura de la API oficial es de 19 de 321 métodos (cerca del 6 %). Además, el árbol de trabajo tiene una regresión que rompe cuatro tests y cinco programas del repositorio que funcionan en `HEAD`. Se propone una arquitectura de declaración, implementación y enlazado, y una hoja de ruta por fases.

## 1. Introducción

La pregunta de partida es si la forma actual de cargar clases y métodos nativos, parecida a la de Lua, es eficiente, dado que cada ejecución del binario vuelve a "instalar" toda la biblioteca, y si existe una arquitectura o API mejor.

Se la descompone en cuatro preguntas de investigación:

- **P1.** ¿Cuánto cuesta hoy la carga, y qué parte del tiempo total representa?
- **P2.** ¿Cómo cargan y despachan sus bibliotecas otros runtimes?
- **P3.** ¿Qué arquitectura y qué API nativa convienen a wollok-rs?
- **P4.** ¿Cuánto falta para cubrir el lenguaje y la biblioteca de Wollok?

## 2. Plan de investigación y método

| Fase | Actividad                                                                                         | Producto                | Pregunta |
| ---- | ------------------------------------------------------------------------------------------------- | ----------------------- | -------- |
| 1    | Lectura del código de `wollok-vm`, `wollok-std`, `wollok-compiler` y partes del lexer y el parser | Mapa del flujo de carga | P1, P3   |
| 2    | Ejecución de tests, clippy, benches existentes y medición del binario                             | Línea base              | P1       |
| 3    | Revisión de documentación y fuentes de otros runtimes y de crates de Rust                         | Estado del arte         | P2       |
| 4    | Inventario de la biblioteca oficial de Wollok y comparación con lo registrado                     | Brechas de API          | P4       |
| 5    | Entradas de prueba descartables para confirmar defectos                                           | Catálogo de defectos    | P4       |
| 6    | Síntesis, alternativas y hoja de ruta                                                             | Este informe            | P3       |

Cada afirmación relevante lleva una etiqueta de evidencia: **[M]** medido, **[E]** confirmado por ejecución, **[C]** deducido por lectura de código, **[I]** estimación o inferencia. Las fuentes externas se citan con número y su nivel de lectura figura en las referencias.

**Entorno.** AMD Ryzen 7 5700U, Windows 11, `rustc` 1.98.0, perfil `release`. Las mediciones de línea base se hicieron sobre una copia limpia de `HEAD` fuera del repositorio. No se modificó código del proyecto.

## 3. Cómo se carga hoy

### 3.1 Flujo por ejecución

```text
leer archivo
 └─ lexer + parser del programa del usuario
     └─ Vm::new() + wollok_std::install()    (registra punteros a función)
         └─ compile(scope, &mut vm)
              ├─ une builtin_sources y los lexea y parsea   (cada ejecución)
              ├─ define builtin_classes ("Array", "Set")
              ├─ compila builtins + usuario como un solo Scope
              └─ emite "main": instancia singletons y corre el top-level
                  └─ vm.run_method(main)
```

La comparación con Lua es correcta en parte. `luaL_openlibs` recorre una tabla estática y carga cada biblioteca en cada estado nuevo [1]. Registrar funciones al arrancar es una práctica normal y barata. wollok-rs agrega algo que `luaL_openlibs` no hace con sus bibliotecas en C: lexear y parsear fuente Wollok en cada arranque.

### 3.2 Cuatro vías de registro [C]

| Vía         | Mecanismo                                | Quién la usa                                      | Clave de búsqueda                   |
| ----------- | ---------------------------------------- | ------------------------------------------------- | ----------------------------------- |
| Primitivos  | `NativeTable::register`                  | `Int`, `Bool`, `Str`                              | `(PrimitiveKind, nombre, aridad)`   |
| Fallback    | `PrimitiveKind::Object`                  | `toString` de objetos                             | igual, solo para objetos de heap    |
| Por clase   | `register_for_class`, variante variádica | `console`, `Array`                                | `(nombre de clase, nombre, aridad)` |
| Declaración | `builtin_sources` y `builtin_classes`    | `console` (fuente), `Array` y `Set` (solo nombre) | texto Wollok o cadena               |

Agregar un tipo obliga a elegir entre estas vías, y algunas se combinan a mano. `console` necesita fuente y registro; `Array` necesita nombre en `builtin_classes`, registro por nombre y un caso especial en el compilador que lo busca por la cadena `"Array"` y aborta con `expect` si no está.

## 4. Mediciones (P1)

### 4.1 Costo actual de carga [M]

Bench existente `benches/pipeline.rs` (criterion, valores centrales):

| Fixture      | Tamaño | `parse` | `parse+compile` | `parse+compile+run` |
| ------------ | ------ | ------- | --------------- | ------------------- |
| `aritmetica` | 590 B  | 553 µs  | 602 µs          | 593 µs              |
| `mensajes`   | 861 B  | 712 µs  | 802 µs          | 805 µs              |

La columna `parse+compile` incluye `Vm::new`, `install` y el parseo de builtins: la diferencia con `parse` es de 49 a 90 µs y abarca además la compilación del usuario.

Marcas de tiempo de `tracing` en ocho ejecuciones con un archivo vacío:

| Tramo                                            | Observado                                      |
| ------------------------------------------------ | ---------------------------------------------- |
| `Vm::new` + `install` + unión de fuentes builtin | 13 a 19 µs (primera ejecución en frío: 404 µs) |
| Lexer + parser de builtins (unos 50 B)           | 77 a 92 µs, mediana 80 µs                      |

Proceso completo, mediana de 50 ejecuciones (más 10 de calentamiento):

| Entrada          | Mediana |
| ---------------- | ------- |
| Archivo vacío    | 10,0 ms |
| `aritmetica.wlk` | 11,3 ms |
| `mensajes.wlk`   | 11,5 ms |
| `duelo.wlk`      | 12,0 ms |

**Respuesta a P1.** La "instalación de las librerías" ronda 0,1 ms, cerca del 1 % del proceso. El resto es sobre todo creación del proceso, inicialización y E/S [I]. Optimizar `install` hoy no tendría efecto perceptible.

### 4.2 El costo que sí importa: el front-end escala mal [M]

Para simular una biblioteca más grande se concatenó el fixture `mensajes.wlk` varias veces y se midió el tramo de parseo (una ejecución instrumentada) y el proceso (mediana de 15).

| Copias | Bytes   | Parseo   | Proceso  | Parseo por KB |
| ------ | ------- | -------- | -------- | ------------- |
| 1      | 862     | 0,85 ms  | 12,2 ms  | 1,0 ms        |
| 12     | 10 344  | 42,9 ms  | 49,9 ms  | 4,2 ms        |
| 42     | 36 204  | 359,7 ms | 342,1 ms | 9,9 ms        |
| 122    | 105 164 | 2 827 ms | 2 844 ms | 26,9 ms       |

El exponente empírico es 1,70 entre las filas 2 y 3 y 1,93 entre las filas 3 y 4: tiende a cuadrático. Con 105 KB el arranque superaría los cerca de 1,2 s que el `README` reporta para wollok-ts [16], aunque aquella medición usa otros programas.

**Causa probable [C].** En `crates/wollok-ast/src/source.rs:160`, `expect_token` ejecuta `self.clone()` antes de consumir el token, también cuando no hay error. `Ast` contiene la cola completa de tokens, y `expect_token` se llama en casi cada `(`, `{`, `}` y `=`. Son O(n) llamadas con copia O(n). `optional` (línea 216) también clona la cola en cada intento. La coincidencia entre código y curva es fuerte, pero no se confirmó con un perfilador.

**Proyección [I].** Si tras corregirlo el parseo fuera lineal a la tasa de la muestra chica (cerca de 1 µs por byte), los cerca de 35 KB de código de `lang.wlk` sin comentarios costarían del orden de 35 ms por arranque. Es tres veces el proceso actual, así que precompilar la biblioteca sí tendrá sentido cuando crezca.

### 4.3 Un error léxico produce un programa vacío [E]

`Ast::new` usa `collect_deque().unwrap_or_else(|_| VecDeque::new())`. Ante cualquier carácter no reconocido, todo el archivo se reemplaza por un programa vacío que termina con código 0. Al pasar `lang.wlk` y `lib.wlk` oficiales por el binario, ambos "ejecutan" sin error en menos de 25 ms. La lectura indica que el lexer falla (por ejemplo, no reconoce `@`). Por eso no fue posible medir el front-end con la biblioteca oficial real.

### 4.4 Costo en ejecución: despacho de nativos [C]

Esta ruta se ejecuta en cada operación, incluso en `1 + 1`, y no se midió de forma aislada.

- **Primitivos.** Cada envío resuelve el selector a texto y recorre linealmente `NativeTable`, comparando clave, aridad y cadena. No hay caché.
- **Nativos de clase** (`console.println`, `add`). Falla la inline cache, falla el `HashMap` de la vtable, se resuelve el nombre del selector y se recorre la tabla comparando nombres de clase. Como el resultado nunca se guarda en la caché, el camino lento se repite siempre.
- **Asignaciones.** Un `Vec` de argumentos en cada envío; los métodos Wollok suman además la pila de su `Frame` y, si tienen locales propios, el crecimiento de ese `Vec`.
- **`Vm::send`** (llamadas desde nativos) crea un `String` en cada `id_of` cuando el receptor es un objeto.

Hoy la tabla tiene 17 entradas en `HEAD` (19 en el árbol de trabajo). La biblioteca oficial declara 111 nativos solo en `lang.wlk` [17], y el propio comentario del código fija ese orden de magnitud como el límite de la búsqueda lineal.

## 5. Estado del arte (P2)

| Runtime          | Qué se prepara al compilar el runtime                                                          | Qué ocurre al arrancar                                            | Cómo despacha lo nativo                    |
| ---------------- | ---------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- | ------------------------------------------ |
| Lua 5.4 [1]      | Tabla estática de bibliotecas C                                                                | `luaL_openlibs` las carga todas; admite precarga diferida         | Función C guardada como valor              |
| Wren [2–5]       | Fuente del core embebido en el binario                                                         | Crea clases base, interpreta `wren_core.wren` y enlaza primitivos | Tabla por clase indexada por símbolo       |
| mruby [6, 7]     | `mrbc` emite bytecode como arreglo C; símbolos preasignados (presym); tablas de métodos en ROM | Monta las capas ROM; copia al escribir                            | Tabla en capas con caché de métodos        |
| CPython 3.11 [8] | Módulos de arranque "congelados" como objetos estáticos                                        | Evita leer y deserializar `__pycache__`                           | Tablas C estáticas                         |
| V8 [9]           | Instantánea del heap ya inicializado                                                           | Deserializa la instantánea                                        | Callbacks fuera de la instantánea          |
| QuickJS [11]     | `qjsc` embebe bytecode en C                                                                    | Carga el bytecode sin parsear                                     | Registro desde C                           |
| JDK 24 [12]      | Caché AOT de clases cargadas y enlazadas                                                       | Reutiliza la caché                                                | No aplica                                  |
| wollok-ts [16]   | Sin bytecode: intérprete de AST                                                                | Construye el entorno                                              | Objeto TS que replica el árbol de paquetes |

**Wren** es la referencia más cercana por tamaño y modelo. Los métodos se identifican por firma con aridad, igual que los selectores de wollok-rs. La documentación del código indica que "the symbol directly maps to an index in this table" [5]. Cada entrada declara si es primitiva, externa o bytecode, y una sola instrucción de llamada resuelve las tres [4]. Las clases heredan copiando los métodos al definirse [2]. Los métodos externos se resuelven una sola vez, al enlazar el método a la clase, y si no se encuentran se produce un error en ese momento [4]. Wren sí interpreta su core en cada arranque [3]; le funciona porque es pequeño.

**mruby** muestra el paso siguiente. Su documentación cuenta unas 40 clases y más de 700 métodos registrados al abrir un estado, que en un microcontrolador ocupan cerca de 14 KB de RAM solo en metadatos, y ofrece tablas estáticas para reducirlo [6]. El sistema presym asigna identificadores a símbolos frecuentes en tiempo de compilación [7].

**Instantáneas.** CPython reporta arranques entre 10 y 15 % más rápidos con módulos congelados [8]. V8 reportó en 2015 la creación de un contexto bajando de 40 ms a menos de 2 ms en escritorio, con la limitación de que la instantánea solo captura su heap [9]. El JEP 483 reporta un 42 % en Spring PetClinic [12]. QuickJS advierte que su bytecode está atado a la versión y no se valida [11]. Son técnicas rentables cuando la inicialización es grande; en wollok-rs todavía no lo es.

**Despacho.** Las cachés en línea polimórficas [13] ya están implementadas (4 entradas) para métodos de usuario. CPython especializa instrucciones en ejecución con cachés en línea (PEP 659) [10]. _Crafting Interpreters_ reporta una mejora de 7,6 veces en su benchmark al fusionar búsqueda e invocación y evitar una asignación intermedia [14]. Las dos son optimizaciones posteriores a unificar el despacho.

### 5.1 Herramientas de Rust relevantes

| Necesidad                   | Opción                          | Observación                                                   |
| --------------------------- | ------------------------------- | ------------------------------------------------------------- |
| Generar el core al compilar | `build.rs` y `OUT_DIR` [18]     | Nativo de Cargo; declarar `rerun-if-changed`                  |
| Serializar el módulo        | `postcard` [19]                 | Formato estable desde 1.0; usa `serde`                        |
| Cargar sin copiar           | `rkyv` [20]                     | Más complejo; solo si la deserialización aparece en el perfil |
| Evitar                      | `bincode` [21]                  | Sin mantenimiento (RUSTSEC-2025-0141)                         |
| Tablas estáticas por nombre | `phf` [22]                      | Innecesario si se enlaza a índices                            |
| Registro distribuido        | `linkme` [23], `inventory` [24] | `inventory` no garantiza orden; hoy no hacen falta            |

## 6. Diagnóstico de la arquitectura y la API actual [C]

**A1. El compilador depende de la VM.** `compile(scope, &mut vm)` escribe en `vm.strings`, `vm.caches` y `vm.globals`, y lee `builtin_sources` y `builtin_classes`. El `Program` resultante no es autocontenido: no se puede guardar, precompilar ni reutilizar en otra VM. Es el principal bloqueo para precompilar y para un REPL.

**A2. No hay enlazado.** El compilador descarta los métodos sin cuerpo, así que `native method` es solo decorativo. Una declaración sin implementación falla recién al llamarla [E]. Tampoco se detecta un registro sin declaración, y las aridades de ambos lados no se comparan.

**A3. Dos modelos de objetos.** Los objetos usan `ClassId` y vtable; los primitivos usan `PrimitiveKind` y una tabla aparte. De ahí que `==` falte en `Str`, `Bool` y objetos [E]: no hay un `Object` raíz del que heredarlo. El fallback `Object` no alcanza a los primitivos.

**A4. La firma nativa no puede fallar.** `fn(&mut Vm, &Program, Value, &[Value]) -> Value` no devuelve errores, por lo que todo error es un `panic!` de Rust y no una excepción Wollok. Cada método repite la extracción y validación del receptor y los argumentos.

**A5. Biblioteca y usuario en el mismo espacio.** Los builtins se concatenan con el programa. La lista se llama `Array` cuando en Wollok es `List` [17], y ese nombre se ve en los errores. `NewArray` guarda los elementos en el vector de campos del objeto, lo que mezcla dos representaciones.

**A6. Obstáculos para un artefacto precompilado.** Los slots de la vtable se asignan iterando un `HashMap`, cuyo orden no está especificado; las inline caches viven en la VM pero sus índices pertenecen a un programa; las constantes no se deduplican.

**A7. Memoria.** No hay recolector. Las cadenas se internan para siempre y cada una se almacena dos veces.

Lo que conviene conservar: la separación en crates, el principio de primitivos sin caja de `docs/vm-design.md`, selectores internados con aridad, la inline cache reservada desde el bytecode y la barrera de escritura.

## 7. Arquitectura propuesta (P3)

### 7.1 Principio: declarar, implementar, enlazar

1. **Declaración.** La API se define en fuente Wollok (`core.wlk`), con `native method` donde corresponda. Es la única fuente de verdad de clases, herencia y firmas.
2. **Implementación.** `wollok-std` expone una tabla estática por clase que asocia selector y aridad con una función de Rust. Alcanza con constantes ordinarias; no hace falta una macro procedural.
3. **Enlazado.** Un paso cruza ambas listas y falla si falta una implementación, si sobra una o si la aridad no coincide. Un test del enlazado basta para que nunca llegue al usuario.

```text
FUENTES               core.wlk (declaración)      tablas nativas (wollok-std)
                             │                              │
OBTENER IMAGEN        compilar el core                      │
(al arrancar o               │                              │
 en build.rs)         imagen del core                       │
                             │                              │
ARRANQUE              enlazar ◄─────────────────────────────┘
                             │
                      compilar usuario contra la imagen
                             │
                      crear Vm  ──►  ejecutar
```

La imagen contiene clases, métodos, selectores, constantes y cadenas. El enlazado ocurre al cargar porque un `build.rs` no puede usar las funciones de su propia crate; el test mencionado lo verifica antes de publicar.

### 7.2 Un solo despacho

- Cada valor, primitivo o no, tiene un `ClassId`; los primitivos usan identificadores reservados sin pasar por el heap.
- La tabla de métodos de cada clase guarda una entrada que es bytecode o nativa, como en Wren [4, 5].
- La herencia y los mixins se resuelven al cargar, copiando o linealizando la tabla, como ya anticipa `docs/vm-design.md` [15].
- `Send` hace siempre lo mismo: clase del receptor, caché, tabla. Desaparecen la búsqueda lineal, la comparación de cadenas y la cadena de fallbacks, y los nativos pasan a beneficiarse de la caché.

Una tabla indexada directamente por símbolo es la opción más rápida a cambio de memoria; el mapa actual por clase es suficiente mientras haya caché. Conviene decidirlo con un benchmark.

### 7.3 Contrato de la API nativa

| Aspecto                  | Hoy                                                 | Propuesto                                        |
| ------------------------ | --------------------------------------------------- | ------------------------------------------------ |
| Resultado                | `Value`                                             | Valor o excepción Wollok                         |
| Errores de tipo          | `panic!`                                            | Excepción con clase, selector y argumento        |
| Argumentos               | Extracción manual                                   | Ayudantes tipados compartidos                    |
| Aridad                   | Exacta o cualquiera, sin verificar contra la fuente | Verificada en el enlazado; variádicos explícitos |
| Acceso a la VM           | `Vm` completa y `Program` aparte                    | Un contexto único que limite lo accesible        |
| Llamadas a código Wollok | `Vm::send` sin caché                                | Misma ruta de despacho, también para closures    |
| Memoria                  | Sin reglas                                          | Regla de enraizado antes de introducir un GC     |

El cambio de firma es barato con 19 métodos y caro con 300.

### 7.4 Alternativas para evitar reparsear el core

| Opción | Qué hace                                                                | Beneficia al CLI de una sola corrida | Complejidad                | Recomendación                     |
| ------ | ----------------------------------------------------------------------- | ------------------------------------ | -------------------------- | --------------------------------- |
| O0     | Corregir el parser y seguir parseando                                   | Sí                                   | Muy baja                   | Hacer ya                          |
| O1     | Compilar el core una vez por proceso y reutilizarlo                     | No (sí tests y REPL)                 | Baja, requiere resolver A1 | Paso intermedio                   |
| O2     | `build.rs` compila el core, serializa e incluye los bytes en el binario | Sí                                   | Media                      | Objetivo                          |
| O3     | Generar estructuras Rust estáticas                                      | Sí, sin deserializar                 | Media a alta               | Solo si O2 aparece en el perfil   |
| O4     | Instantánea del heap inicializado                                       | Sí                                   | Alta                       | No se justifica hoy               |
| O5     | Carga diferida de módulos                                               | Parcial                              | Media                      | Considerar para `game` y `mirror` |

En O2, los punteros a función no se serializan: la imagen guarda una referencia estable (clase, selector, aridad o índice) que se resuelve al cargar. Como la imagen se genera en la misma compilación, no hay problema de compatibilidad entre versiones. `wollok-std` puede depender del compilador solo como dependencia de compilación, sin crear un ciclo con las crates actuales [C].

**Criterio de decisión [I].** Pasar de O0 a O2 cuando la carga del core, medida con criterion, supere unos 2 ms (cerca del 20 % del proceso actual). El umbral es una propuesta y se puede ajustar.

## 8. Estado de la API y detalles pendientes (P4)

### 8.1 Cobertura de la biblioteca [C]

Conteo sobre `wollok-language`, commit `b23cbf0` [17], con expresiones regulares sobre declaraciones `method`; es aproximado y no incluye métodos heredados. La columna final cuenta coincidencias de nombre y aridad en el árbol de trabajo; la semántica suele ser parcial.

| Tipo                       | Métodos oficiales | Nativos oficiales | En wollok-rs | Detalle                                        |
| -------------------------- | ----------------- | ----------------- | ------------ | ---------------------------------------------- |
| `Object`                   | 17                | 5                 | 1            | `toString`                                     |
| `Number`                   | 44                | 21                | 10           | Solo enteros: `+ - * / % < <= > >= toString`   |
| `String`                   | 33                | 18                | 1            | `+`                                            |
| `Boolean`                  | 7                 | 7                 | 4            | `negate`, `toString`; `&&` y `\|\|` por saltos |
| `Collection`               | 52                | 1                 | 0            | Casi todo depende de closures                  |
| `List`                     | 31                | 15                | 2            | `add`, `toString`                              |
| `Set`                      | 22                | 14                | 0            | Solo el nombre de clase                        |
| `Dictionary`               | 16                | 8                 | 0            |                                                |
| `Range`                    | 26                | 2                 | 0            |                                                |
| `Closure`                  | 2                 | 2                 | 0            |                                                |
| `Exception`                | 9                 | 3                 | 0            | Subclases tampoco                              |
| `Date` y `calendar`        | 23                | 14                | 0            |                                                |
| `Pair`, `collection`, `io` | 21                | 1                 | 0            |                                                |
| `console` (`lib.wlk`)      | 4                 | 4                 | 1            | `println`                                      |
| `assert`, `StringPrinter`  | 14                | 0                 | 0            |                                                |
| **Total**                  | **321**           | **115**           | **19**       | **5,9 %**                                      |

Quedan fuera `game.wlk` (19 líneas con `native`) y `mirror.wlk` (3). `Int` además responde `==` y `!=`, que en la biblioteca oficial provienen de `Object`.

### 8.2 Cobertura del lenguaje [C, E]

Sí: funciona. Parcial: funciona con límites. No: ausente o rechazado.

| Característica                           | Lexer y parser | Compilador y VM | Nota                                                   |
| ---------------------------------------- | -------------- | --------------- | ------------------------------------------------------ |
| `object`, `self`, `return`, `if`         | Sí             | Sí              | En `HEAD`                                              |
| `class` y `new`                          | Sí             | Parcial         | Argumentos descartados; parámetros nombrados dan error |
| `property`                               | Sí             | Parcial         | El setter es `x=`, no `x(v)`                           |
| Enteros                                  | Parcial        | Parcial         | Sin menos unario ni mensajes a literales               |
| Decimales                                | Sí             | No              | Sin ningún método                                      |
| Cadenas                                  | Parcial        | Parcial         | Sin secuencias de escape ni `==`                       |
| `var`                                    | No             | No              | El dialecto usa `let`                                  |
| `inherits`                               | Sí             | No              | Se ignora sin aviso                                    |
| `super`, mixins                          | Sí             | No              |                                                        |
| `override`, `abstract`                   | Sí             | No              | Se aceptan sin semántica                               |
| Literal de lista                         | Sí             | Parcial         | Solo árbol de trabajo                                  |
| Literal de conjunto                      | Sí             | No              |                                                        |
| Closures                                 | Sí             | No              |                                                        |
| `try` y `catch`                          | Parcial        | No              | Sin `then always` ni catch por tipo                    |
| `throw`                                  | No             | No              | No es palabra clave                                    |
| `import`                                 | Sí             | No              |                                                        |
| `describe`, `test`, `program`, `package` | No             | No              | Solo existen en lexer o AST                            |
| `?`, `===`, `->`, `..`, `+=`, `@`        | No             | No              | `?` documentado en `docs/`                             |
| `fallible`                               | Parcial        | No              | Sin operadores `?` y `!`                               |
| `initialize`                             | No aplica      | No              |                                                        |

### 8.3 Defectos encontrados

Severidad alta: resultado incorrecto en silencio o rotura de algo que funcionaba.

| ID  | Sev.  | Defecto                                                                                                                           | Evidencia                            |
| --- | ----- | --------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------ |
| D1  | Alta  | `collect_classes_into` usa `filter_map(\|_\| None)`: ninguna clase tiene campos. Fallan 4 tests y 5 programas que andan en `HEAD` | [E] `wollok-compiler/src/lib.rs:108` |
| D2  | Alta  | Un error léxico produce un programa vacío con código 0                                                                            | [E] `source.rs:30`                   |
| D3  | Alta  | `const b = a-1` deja `b` igual a `a`: `-1` se lexea como literal                                                                  | [E] imprime 10 con `a = 10`          |
| D4  | Alta  | Parseo casi cuadrático                                                                                                            | [M] sección 4.2                      |
| D5  | Alta  | `inherits` se ignora; el fallo aparece al enviar el mensaje                                                                       | [E]                                  |
| D6  | Alta  | La suma de enteros desborda en silencio en `release`                                                                              | [E]                                  |
| D7  | Media | Una `const` se puede reasignar                                                                                                    | [E]                                  |
| D8  | Media | `==` falla en `String`, `Boolean` y objetos                                                                                       | [E]                                  |
| D9  | Media | Decimales, `**`, `null.toString` y `1 + "a"` abortan                                                                              | [E]                                  |
| D10 | Media | División por cero es un `panic!`                                                                                                  | [E]                                  |
| D11 | Media | Desborde de pila entre 1 000 y 3 000 llamadas recursivas                                                                          | [E]                                  |
| D12 | Media | `p.x(5)` no existe como setter, contra `docs/objects.md`                                                                          | [E]                                  |
| D13 | Media | `5.toString()` y `-x` no parsean                                                                                                  | [E]                                  |
| D14 | Media | Un error de compilación termina con código 0                                                                                      | [E] `src/main.rs`                    |
| D15 | Baja  | `main.rs` pasa el contenido del archivo como nombre a `from_tokens`                                                               | [C]                                  |
| D16 | Baja  | Código muerto (`collect_classes`) genera avisos y CI usa `-D warnings`                                                            | [E]                                  |
| D17 | Baja  | Una lista que se contiene a sí misma recursaría sin fin en `toString`                                                             | [C]                                  |
| D18 | Baja  | `wollok-cli` es un binario residual que lee `../example.wlk`                                                                      | [C]                                  |

La regresión D1 está solo en cambios sin commitear. La función anterior, que sí recolecta campos, sigue en el mismo archivo.

### 8.4 Documentación desactualizada [C]

- `README.md` marca listas y conjuntos como implementados (en `HEAD` solo se parsean) y el polimorfismo como planificado, aunque el despacho dinámico existe.
- `docs/backlog.md` dice que la biblioteca de cadenas está vacía; ya tiene `+`.
- `docs/collections.md` declara los literales "completamente funcionales".
- `docs/comparison.md` afirma 95 % de compatibilidad; no se encontró evidencia, y los fuentes oficiales hoy no se procesan.
- `docs/advanced.md` usa `constructor`, que no aparece en `lang.wlk` oficial; allí se usa `initialize`.

El reporte `report-18-09-2026.txt`, sin versionar, indica 76,1 % de cobertura de líneas a esa fecha.

## 9. Hoja de ruta

Tamaño relativo: S (chico), M (medio), L (grande). No son estimaciones de tiempo.

| Fase | Contenido                                                     | Tamaño | Criterio de salida                                            |
| ---- | ------------------------------------------------------------- | ------ | ------------------------------------------------------------- |
| F0   | Corregir D1 y D16; commitear listas por etapas                | S      | Tests, clippy y todos los ejemplos en verde                   |
| F1   | Front-end: D4, D2, D3, D13, D14, D15                          | S a M  | Duplicar el tamaño duplica el tiempo; ningún error silencioso |
| F2   | Imagen autocontenida (A1) y despacho unificado (A3, A6)       | M a L  | `compile` no recibe la VM; una sola ruta en `Send`            |
| F3   | Contrato nativo, `core.wlk` y enlazador (A2, A4, A5)          | M      | Todo `native` verificado por un test; errores sin `panic!`    |
| F4   | Herencia, `super`, mixins, `initialize`, parámetros nombrados | M a L  | Ejemplos de polimorfismo oficiales                            |
| F5   | Closures y excepciones                                        | L      | `forEach` escrito en Wollok funciona                          |
| F6   | Colecciones, `Number` decimal, `String`, `assert`             | L      | Cobertura medida por un script de la tabla 8.1                |
| F7   | Imagen precompilada (O2)                                      | M      | Carga del core bajo el umbral de 7.4                          |
| F8   | GC, módulos, `describe` y `test`, REPL                        | L      | Según demanda                                                 |

El orden importa: la herencia y las closures anteceden a las colecciones porque la biblioteca oficial las define sobre `Collection` en Wollok. La decisión de dialecto (7.5) debe tomarse antes de F3. F7 puede adelantarse si el umbral se cruza antes.

### 9.1 Qué medir de aquí en adelante

- Un bench de arranque que separe `install`, carga del core y compilación del usuario.
- Un bench de escalado del parser con al menos tres tamaños.
- Un bench de envíos (primitivo, nativo de clase, método de usuario) antes y después de F2.
- Un perfil del lexer: a tamaño chico ya cuesta cerca de 1 µs por byte y su causa no se investigó.

## 10. Amenazas a la validez

- Una sola máquina y sistema operativo; la medición de proceso incluye la sobrecarga del lanzador de .NET.
- Las marcas de tiempo de `tracing` incluyen el costo de escribir los logs.
- El corpus de escalado es sintético: repite un archivo y termina en error de compilación por clase duplicada. El parseo se mide antes de ese error.
- Cada punto de parseo de la sección 4.2 es una sola ejecución instrumentada.
- El despacho de nativos se analizó por lectura, sin medición.
- Algunas fuentes se leyeron como extracto o resumen; las referencias lo indican.
- La guía web oficial de Wollok no devolvió contenido; la semántica se tomó de los fuentes de la biblioteca.

## 11. Conclusiones

1. Registrar nativos en cada ejecución no es un problema de rendimiento: cuesta del orden de 0,1 ms contando los builtins.
2. El riesgo real es que la biblioteca en Wollok se parsee en cada arranque con un parser casi cuadrático. Corregirlo es el cambio de mayor retorno por esfuerzo.
3. La mejora de arquitectura es unificar: una declaración en Wollok, una tabla de implementaciones, un enlazado verificado y un solo despacho. Eso resuelve a la vez la API, parte del rendimiento en ejecución y el camino a la precompilación.
4. Precompilar con `build.rs` es la técnica adecuada, pero después de separar la imagen de la VM y cuando una medición lo justifique.
5. Antes de seguir ampliando, hay que recuperar el estado verde y eliminar los fallos silenciosos.

## Referencias

Consultadas el 29 de noviembre de 2026. Nivel de lectura: **L** página leída; **P** lectura parcial o resumida; **B** solo extracto de buscador.

1. Lua 5.4, `linit.c`. <https://www.lua.org/source/5.4/linit.c.html> (L)
2. Wren, _Performance_. <https://wren.io/performance.html> (L)
3. Wren, `wren_core.c`. <https://raw.githubusercontent.com/wren-lang/wren/main/src/vm/wren_core.c> (L)
4. Wren, `wren_vm.c`. <https://raw.githubusercontent.com/wren-lang/wren/main/src/vm/wren_vm.c> (P)
5. Wren, `wren_value.h`. <https://raw.githubusercontent.com/wren-lang/wren/main/src/vm/wren_value.h> (L)
6. mruby, _ROM Method Tables_. <https://mruby.org/docs/api/file.rom-method-table.html> (L)
7. mruby, _Compiler Pipeline Internals_. <https://mruby.org/docs/api/file.compiler.html> (L)
8. Python, _What's New in Python 3.11_. <https://docs.python.org/3/whatsnew/3.11.html> (P)
9. V8, _Custom startup snapshots_, 2015. <https://v8.dev/blog/custom-startup-snapshots> (L)
10. M. Shannon, _PEP 659: Specializing Adaptive Interpreter_. <https://peps.python.org/pep-0659/> (B)
11. QuickJS, documentación. <https://bellard.org/quickjs/quickjs.html> y <https://www.mintlify.com/quickjs-ng/quickjs/cli/qjsc> (B)
12. OpenJDK, _JEP 483: Ahead-of-Time Class Loading & Linking_. <https://openjdk.org/jeps/483> (B)
13. U. Hölzle, C. Chambers y D. Ungar, _Optimizing Dynamically-Typed Object-Oriented Languages with Polymorphic Inline Caches_, ECOOP 1991. <https://bibliography.selflanguage.org/pics.html> (B)
14. R. Nystrom, _Crafting Interpreters_, "Methods and Initializers". <https://craftinginterpreters.com/methods-and-initializers.html> (P)
15. Documentación interna: `docs/vm-design.md` y `docs/backlog.md`. (L)
16. wollok-ts, _Interpreter_, <https://uqbar-project.github.io/wollok-ts/pages/Implementation-Details/Interpreter>; la cifra de 1,2 s proviene del `README.md` de este repositorio. (L)
17. uqbar-project, `wollok-language`, commit `b23cbf08b38c56f8e1832504012c413eaf0eaec2`. <https://github.com/uqbar-project/wollok-language> (P)
18. Cargo, _Build Scripts_. <https://doc.rust-lang.org/cargo/reference/build-scripts.html> (L)
19. `postcard`. <https://docs.rs/postcard/latest/postcard/> (L)
20. `rkyv`. <https://rkyv.org/> (P)
21. RustSec, _RUSTSEC-2025-0141_. <https://rustsec.org/advisories/RUSTSEC-2025-0141> (B)
22. `phf`. <https://docs.rs/phf/latest/phf/> (L)
23. `linkme`. <https://docs.rs/linkme/latest/linkme/> (L)
24. `inventory`. <https://docs.rs/inventory/latest/inventory/> (L)

## Apéndice A. Entradas de confirmación

Archivos descartables, ejecutados fuera del repositorio con el binario de `HEAD`.

| ID  | Entrada (resumida)                              | Resultado                  |
| --- | ----------------------------------------------- | -------------------------- |
| D3  | `const b = a-1` con `a = 10`                    | Imprime 10                 |
| D2  | Un `println` seguido de `@` o `?`               | Sin salida, código 0       |
| D5  | `B inherits A`, enviar un método de `A`         | `B does not understand #m` |
| D6  | `9223372036854775807 + 1`                       | Imprime el mínimo entero   |
| D7  | `const a = 1` y luego `a = 2`                   | Imprime 2                  |
| D8  | `"a" == "a"`, `true == true`, `o == o`          | Aborta                     |
| D9  | `1.5 + 1`, `2 ** 3`, `println(null)`, `1 + "a"` | Aborta                     |
| D10 | `1 / 0`                                         | Aborta                     |
| D11 | Recursión de 1 000, 3 000 y 10 000              | Anda, desborda, desborda   |
| D12 | `p.x(5)` sobre una `property`                   | `p does not understand #x` |
| D13 | `5.toString()`, `-x`                            | Error de parseo            |

## Apéndice B. Reproducción de las mediciones

1. Exportar `HEAD` a un directorio temporal con `git archive` y compilar en `release`.
2. Ejecutar `cargo bench --bench pipeline -- --warm-up-time 1 --measurement-time 3`.
3. Para los tramos de arranque, ejecutar el binario con `RUST_LOG=wollok_ast::ast=info` y restar marcas de tiempo.
4. Para el escalado, concatenar `benches/fixtures/mensajes.wlk` 1, 12, 42 y 122 veces.
5. Para el estado del árbol de trabajo, `cargo test --workspace --no-fail-fast` y `cargo clippy --workspace --all-targets`.
