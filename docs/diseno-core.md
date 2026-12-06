# Diseño del core: despacho único, herencia y core precompilado

Decisiones tomadas el 6 de diciembre de 2026, después de terminar los pasos 0
a 4 de [core-wlk.md](core-wlk.md). Cubre las fases F2, F4 y F7 del
[informe de la stdlib](research/informe-stdlib-api.md). Se implementa después de
F1 ([fase-0-1](fase-0-1.typ)).

## Problemas del estado actual

1. **Hay dos caminos de despacho.** Si el receptor es un objeto, se busca en la
   vtable de su clase y, si no está, el nativo por nombre de clase
   (`vm.rs`, `Instr::Send`). Si es un primitivo, se va directo a
   `native::dispatch` por `PrimitiveKind`, sin mirar ninguna clase.
2. **Para los primitivos, `core.wlk` es solo documentación.** Un método escrito
   en Wollok dentro de `class Number` compila, pero `5.max(3)` falla con
   "does not understand", porque el camino de los primitivos no mira la vtable.
3. **Hay tres nombres para cada primitivo.** `core.wlk` dice `Number`, Rust dice
   `PrimitiveKind::Int` y los errores dicen `Integer` (`receiver_kind_name`).
   La correspondencia está escrita solo en el test de enlazado. `Float` existe
   en la VM sin clase ni nativos.
4. **Los nativos se registran con strings.** Están `register(PrimitiveKind, ..)`
   y `register_for_class("Array", ..)`. En ejecución, cada vez que la vtable no
   tiene el método, se compara el nombre de la clase como string.
5. **Los `install` no son parejos.** Algunos reciben `&mut NativeTable` y otros
   `&mut Vm`.
6. **No hay herencia** (D5). `ClassDef` no tiene padre, y `Object` es un balde de
   nativos (`PrimitiveKind::Object`), no una clase raíz.
7. **`core.wlk` se parsea y compila en cada ejecución.** No se puede evitar
   mientras `compile` reciba `&mut Vm` y deje estado en él: slots de caché,
   globales y strings internados.

## Diseño objetivo

### Clases del core con ids fijos

`core.wlk` se compila siempre primero y en un orden fijo, así que sus clases
ocupan los primeros `ClassId`. La VM los expone como constantes:

```rust
pub mod core_class {
  pub const OBJECT: ClassId = ClassId(0);
  pub const NUMBER: ClassId = ClassId(1);
  pub const BOOLEAN: ClassId = ClassId(2);
  pub const STRING: ClassId = ClassId(3);
  pub const ARRAY: ClassId = ClassId(4);
}
```

Al terminar de compilar el core, un assert verifica que el nombre de cada
constante coincida con la clase en esa posición. En F7 el `build.rs` genera
estas constantes a partir de `core.wlk` y el assert deja de ser necesario.

### Registro de nativos por `ClassId`

Una sola función de registro, con la misma forma en todos los módulos:

```rust
// wollok-std/src/numbers/mod.rs
pub fn install(natives: &mut NativeTable) {
  natives.register(core_class::NUMBER, "+", 1, plus);
  natives.register(core_class::NUMBER, "toString", 0, to_string);
}
```

Se eliminan `PrimitiveKind` como clave, `register_for_class` y
`register_variadic_for_class`. El variádico de `console.println` se resuelve
como un parámetro de aridad (`Arity::Any`) en `register`, o declarando
`println` con un solo argumento y dejando la concatenación para Wollok.

### Los nativos van en la vtable

`MethodRef` pasa a ser un enum:

```rust
pub enum MethodRef {
  Bytecode(u32),
  Native(NativeFn),
}
```

Al compilar `native method +(other)` dentro de `Number`, el compilador busca la
función registrada para `(NUMBER, "+", 1)` y la pone en la vtable. Si no hay
ninguna, es un error de compilación. Al terminar el core, se verifica el otro
sentido: un nativo registrado que ninguna clase declara también es un error.
Con esto el test de enlazado (`wollok-std/tests/link.rs`) se vuelve redundante.

### Despacho único

Para cualquier receptor:

1. Valor → `ClassId`. Un primitivo se resuelve con un `match` constante
   (`Value::Int(_) | Value::Float(_) => NUMBER`, `Value::Bool(_) => BOOLEAN`,
   ...); un objeto, con su clase en el heap.
2. Se busca el selector en la vtable de esa clase, con caché inline. Puede dar
   un método en bytecode o un nativo.
3. Si no está, "does not understand", con el nombre de la clase de Wollok.

`native::dispatch`, el fallback por string y `receiver_kind_name` desaparecen.
La caché inline empieza a servir también para los primitivos.

### Herencia con `Object` como raíz

- `ClassDef` gana `parent: Option<ClassId>`. Una clase sin `inherits` tiene
  padre `Object`; solo `Object` tiene `None`. Los primitivos heredan igual que
  cualquier clase.
- **Vtables aplanadas al definir la clase:** se copia la vtable del padre y se
  ponen encima los métodos propios. La búsqueda en ejecución sigue siendo un
  acceso al hash, sin recorrer la cadena. Vale porque las clases no cambian
  después de compilar.
- Los nativos heredan solos, porque están en la vtable.
- Las clases se definen en orden topológico de herencia, padre antes que hijo.
  Un ciclo es un error de compilación.
- `Object` concentra los métodos de utilidad: `toString`, `==`, `!=`,
  `className` y los que se agreguen. Los que se puedan escribir en Wollok van
  en Wollok; los que necesitan la VM (identidad, nombre de clase) son nativos.

### `compile` puro

`compile(scope) -> Program`, sin `&mut Vm`. Lo que hoy reserva en la VM pasa al
`Program`: cantidad de slots de caché, cantidad de globales y tabla de strings.
La VM los crea al cargar el programa. Es lo que permite precompilar el core y
compilar sin tener una VM armada.

### Core precompilado

`wollok-std/build.rs` compila `core.wlk` en tiempo de build, serializa el
`Program` resultante y lo embebe con `include_bytes!`. En ejecución, el
programa del usuario se compila encima del core ya cargado. El mismo `build.rs`
genera las constantes de `core_class`.

Opciones descartadas:

- **Seguir compilando en cada ejecución:** alcanza mientras `core.wlk` tenga
  pocas líneas, pero el costo crece con la stdlib.
- **Generar código Rust (`static` arrays) desde `build.rs`:** costo cero al
  arrancar, pero el generador es más difícil de mantener y depurar.

Antes de hacerlo, medir con el bench de F1 cuánto cuesta hoy compilar el core.
Se justifica cuando ese costo aparezca en la medición.

## Orden de implementación

| Fase | Contenido                                                                | Depende de |
| ---- | ------------------------------------------------------------------------ | ---------- |
| F2   | `compile` puro, ids fijos, registro por `ClassId`, `MethodRef` enum, despacho único | F1         |
| F4   | Herencia, `Object` raíz, vtables aplanadas, orden topológico             | F2         |
| F7   | `build.rs`: core precompilado y constantes generadas                     | F2         |

## Criterios de salida

- **F2:** un solo camino de despacho en `Instr::Send` y en `Vm::send`. Ningún
  string en la búsqueda de métodos en ejecución. Un `native method` sin
  implementación no compila. Los errores usan los nombres de `core.wlk`.
- **F4:** `5.max(3)` funciona con `max` escrito en Wollok en `class Number`. Un
  método definido en `Object` responde en cualquier objeto, primitivos
  incluidos. Un override en una subclase gana sobre el del padre.
- **F7:** el binario no parsea `core.wlk` al arrancar. El bench muestra la
  diferencia.

## Fuera de alcance

- Errores como excepciones de Wollok (F3). Mientras tanto los nativos siguen
  usando `expect`.
- Mixins.
- La decisión de dialecto (`Array` o `List`, `let` o `var`): sigue pendiente
  como ADR, ver [core-wlk.md](core-wlk.md).
