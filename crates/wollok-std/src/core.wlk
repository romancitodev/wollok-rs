// Biblioteca base de wollok-rs: solo declara lo que hoy tiene implementación.

class Object {
  native method toString()
}

// Operadores (+ - * / % < <= > >= == !=) pendientes: el parser no admite
// operadores como nombre de método.
class Number {
  native method toString()
}

class Boolean {
  native method negate()
  native method toString()
}

// `+` pendiente, por lo mismo que en Number.
class String {}

class Array {
  native method add(element)
  native method toString()
}

object console {
  native method println(obj)
}
