# Cómo funcionan el compilador y la VM

Describe el código tal como está hoy. Las razones de diseño están en [vm-design.md](vm-design.md).

## Compilador (`wollok-compiler`)

Recibe el AST y devuelve un `Program`: las clases, los métodos en bytecode, las constantes, los strings y los nombres de los mensajes.

```mermaid
flowchart TD
    IN["AST del usuario + core.wlk"]
    P1["Registra clases, objetos y sus atributos"]
    P2["Compila los métodos de cada uno"]
    P3["Compila las sentencias sueltas como main"]
    OUT["Program"]

    IN --> P1 --> P2 --> P3 --> OUT
```

- Primero registra todo y después compila, así un método puede nombrar algo declarado más abajo.
- Cada `property` genera un getter, y un setter si no es `const`.
- Los valores iniciales de los atributos forman un constructor.
- Un nombre suelto se busca como variable local, después como atributo y por último como objeto global. Si no es ninguno, es un error de compilación.
- Los operadores son mensajes: `a + b` le manda `+` a `a`. La excepción son `&&` y `||`, que son saltos para poder cortar antes.

## VM (`wollok-vm`)

Es una máquina de pila: cada instrucción pone o saca valores. Antes de ejecutar, carga los strings y reserva lugar para los objetos globales y las caches. Después corre `main`, que crea los objetos y sigue con las sentencias sueltas.

Casi todo el trabajo es mandar mensajes (`Send`):

```mermaid
flowchart TD
    S["Send"] --> Q{"¿El receptor es un objeto?"}
    Q -->|no| N["Método nativo de su tipo"]
    Q -->|sí| C{"¿Está en la tabla de su clase?"}
    C -->|bytecode| B["Ejecuta su bytecode"]
    C -->|nativo| R["Ejecuta la función de Rust"]
    C -->|no está| F["Método nativo de Object"]
```

- Para no buscar el método cada vez, cada `Send` tiene una cache con hasta 4 clases.
- Si no se encuentra el método, la ejecución se corta con un error.
- Números, booleanos y strings no son objetos del heap.
- Los métodos nativos están escritos en Rust, en `wollok-std`. Los de las clases se enlazan al compilar; si falta uno, no compila.

## Lo que todavía no hace

Herencia, `super`, closures, sets, `try` / `catch`, argumentos en `new` y liberar memoria. El detalle está en [backlog.md](backlog.md).
