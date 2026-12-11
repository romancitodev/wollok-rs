# Construcción de objetos

Diseño acordado para `new` e `initialize`. Implementado: los inicializadores de
campos (propios y heredados), la herencia de métodos y el paso 1 del orden de
implementación (`initialize()` sin parámetros).

## Sintaxis

| Forma | Efecto |
|---|---|
| `new Punto()` | defaults y, si existe, `initialize()` |
| `new Punto(x = 1)` | asigna el campo `x`, corre los demás defaults, llama a `initialize()` |
| `new Punto(1, 2)` | corre los defaults, llama a `initialize(1, 2)` |
| `new Punto(1, y = 2)` | error de compilación |

Los argumentos con nombre son los de Wollok oficial: asignan campos, no son
parámetros de `initialize`. Los posicionales son una extensión de wollok-rs para
compatibilidad con código viejo.

## Reglas

- Un argumento con nombre reemplaza al default del campo, que no se evalúa.
- Un campo `const` se puede asignar con nombre en el `new`.
- Nombrar un campo que no existe es un error de compilación.
- `x = null` cuenta como asignado.
- Los posicionales tienen que coincidir con la aridad de `initialize`. Si no hay
  `initialize`, no se aceptan.
- `init_arity` es la del `initialize` propio o, si no tiene, la del padre. El
  propio tapa al heredado aunque tenga otra aridad.
- Un `object` corre su `initialize()` al crearse. Con parámetros es un error.

## Flujo

En compilación, `ClassInfo` guarda `init_arity: Option<u8>` junto a los campos.

`new C(x = 5)`, con la pila a la derecha:

```
NewInstance C          [c]       reserva, con los campos sin asignar
PushConst 5            [c, 5]
InitField x            [c]
RunCtor                [c]       defaults de los campos sin asignar
Dup                    [c, c]
Send initialize/0      [c, r]    solo si la clase tiene initialize
Pop                    [c]
```

Con posicionales no hay `InitField`, y los argumentos van entre `Dup` y `Send`.
Por eso se evalúan después de los defaults.

Instrucciones nuevas: `InitField`, `RunCtor`, `Dup` y `JumpIfSet`. `NewInstance`
deja de correr el constructor. Cada inicializador queda precedido por un
`JumpIfSet` que lo saltea.

"Sin asignar" es un valor interno distinto de `null`. Un default que lee un
campo todavía sin asignar tiene que ver `null`, como hoy.

## `super`

`super(args)` llama a la versión del padre del método en el que está escrito.
Se resuelve contra la clase donde aparece, no contra la del receptor. Con
herencia simple alcanza con la vtable del padre, ya compilada.

Con mixins el "siguiente" depende de la clase concreta. La opción prevista es
compilar el método del mixin una vez por cada clase que lo incluye.

## Limitaciones

Los defaults se evalúan en orden de declaración, con los del padre primero. En
Wollok oficial son diferidos, así que `const doble = x * 2` declarado antes que
`x` funciona allá y acá no (salvo que `x` venga en el `new`).

Los `object` se crean en orden de archivo. Si el `initialize` de uno usa otro
`object` declarado después, ese global todavía es `null`.

## Orden de implementación

1. `initialize()` sin parámetros: `Dup`, `init_arity`, clases y `object`.
2. Posicionales y chequeo de aridad.
3. Con nombre: `InitField`, `RunCtor`, `JumpIfSet`.
4. `super`.
