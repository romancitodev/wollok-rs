# Estado (2026-12-13)

## Foco
Hito 1: herencia clásica al 100%, construcción de objetos (`docs/constructores.md`).

## Hecho
- Pasos 1 y 2: `initialize()` y posicionales con aridad.
- `RunCtor` + `JumpIfSet` con máscara de campos dados (`3f78a1d`).
- Paso 3: `new X(campo = valor)` (T-1), con tests en `wollok-std/tests/eval.rs`. Sin commitear.

## Próximo paso
T-2: errores que faltan de `new` (mezcla posicional/nombrado en el parser, más de 63 campos). Después T-3, `super`.

## Bloqueos
- `simple`, `cuenta_bancaria`, `pajaro`, `propiedades` fallan con `must override` (T-4).

## Sin commitear
Código de T-1, `examples/duelo.wlk`, `docs/bitacora/`, `docs/backlog.md`, `docs/pendiente.md`, `docs/adr/`, `docs/research/`, `.zed/`. No commitear borradores sin que se pida.
