# Herencia: dónde quedamos

Notas del 8 de diciembre de 2026 para retomar. Amplían la fase F4 de
[diseno-core.md](diseno-core.md).

## Estado

Hecho (despacho único, F2):

- Todo mensaje va por valor → `ClassId` → vtable (`Vm::class_of`).
- Cada clase arranca con una copia de la vtable de `Object`.
- Se borraron `native::dispatch` y los fallbacks por nombre.
- Limpieza de tests y bench de recursión.

Escrito: `ClassLike::parent` en `crates/wollok-compiler/src/class.rs`. Todavía
nadie lo llama. Detalle pendiente: el mensaje de error sugiere mixins, que aún no
existen, y no dice qué clase falló.

Se sigue por la función que ordena (paso 1).

## Decisiones

- Primero una superclase como máximo. Mixins después.
- Con mixins gana el último. `super` va al siguiente en la linearización.
- Se mantienen `Array` y `let`.
- Por ahora todo es `Send`. Instrucciones especializadas, más adelante.

## Pasos

1. **Ordenar padres antes que hijos.**
   - Variante `InheritanceCycle(nombre)` en `error.rs`, con su `Display`.
   - `ClassLike::parent`.
   - Función que ordena `class_like_items`, llamada en `lib.rs` antes de
     `collect_classes_into`. Los ids salen ya en orden.
2. **Vtable del padre.** Reemplaza a `object_vtable`: cada clase copia la de su
   padre (`Object` por defecto) y pisa con la propia. Sin core no hay padre por
   defecto.
3. **Campos heredados.** Los del padre primero, en los mismos índices.
4. **Inicializadores del padre.** El ctor del hijo corre también los del padre.
5. **`super`.** Se busca en el padre de la clase **que define el método**, no en
   la del receptor.

Ordenar con índices, para que los nombres duplicados lleguen a
`collect_classes_into`:

```text
listos = []

visitar(i, en_camino):
    si i está en listos:     volver
    si i está en en_camino:  InheritanceCycle
    en_camino.agregar(i)
    si items[i].parent() es Some(nombre):
        j = posición del item con ese nombre     // no existe: UndefinedName
        visitar(j, en_camino)
    en_camino.sacar(i)
    listos.agregar(i)

para cada i: visitar(i, [])
```

`visitar` va como `fn`: una closure no puede llamarse a sí misma.

## Trampas

- Los variádicos se insertan en la vtable **después** de definir las clases
  (final de `compile`), así que una subclase no los hereda al copiar.
- `compile_property` busca el campo por nombre: decidir qué pasa si el hijo
  repite un campo del padre.
- Los mixins hoy se ignoran sin aviso. Conviene rechazarlos con `Unsupported`.

## Tests pendientes

- Hijo declarado antes que el padre.
- Ciclo y padre inexistente.
- Heredar método, getter, setter y `toString`; el override gana.
- Un método del padre que hace `self.x()` llega al override del hijo.
- Campos de padre e hijo sin pisarse, con sus inicializadores.
- `super` en tres niveles, con argumentos.

## Después: la pila de la VM

Cada `Send` reserva `Vec`s y recurre sobre la pila de Rust.

- **Etapa A:** una sola pila de valores en la `Vm`; el frame guarda `base`.
- **Etapa B:** pila de frames y un solo bucle. Salir al volver a la profundidad
  de entrada, porque los nativos reentran con `Vm::send`.

Línea de base (`cargo bench --bench pipeline -- run/`): `run/recursion` 4,22 ms,
`run/aritmetica` 6,6 µs, `run/mensajes` 14,4 µs.
`deep_recursion_does_not_overflow` está ignorado hasta la etapa B.

## Ideas anotadas

- La `VTable` (hash → slot → `Vec`) podría ser un solo `HashMap`: fue más rápido
  en microbenchmark, con poco efecto en un programa real.
- `SendSlot` con slots fijos: no depende del sistema de tipos, solo de saber la
  clase al compilar. Necesita que el orden de slots sea estable entre padre e
  hijo, y hoy `ClassTable::define` no lo garantiza.
