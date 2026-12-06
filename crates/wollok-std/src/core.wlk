// Biblioteca base de wollok-rs: solo declara lo que hoy tiene implementación.

class Object {
  native method toString()
}

class Number {
  native method +(other)
  native method -(other)
  native method *(other)
  native method /(other)
  native method %(other)
  native method <(other)
  native method <=(other)
  native method >(other)
  native method >=(other)
  native method ==(other)
  native method !=(other)
  native method toString()
}

class Boolean {
  native method negate()
  native method toString()
}

class String {
  native method +(other)
}

class Array {
  native method add(element)
  native method toString()
}

object console {
  native method println(obj)
}
