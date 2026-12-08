// Biblioteca base de wollok-rs: solo declara lo que hoy tiene implementación.

class Object {
  native method toString()
}

class Number inherits Object {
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

class Boolean inherits Object {
  native method negate()
  native method toString()
}

class String inherits Object {
  native method +(other)
  native method toString()
}

class Array inherits Object {
  native method add(element)
  native method toString()
}

object console {
  native method println(obj)
}
