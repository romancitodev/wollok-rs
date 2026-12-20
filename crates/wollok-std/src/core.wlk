// Biblioteca base de wollok-rs: solo declara lo que hoy tiene implementación.

class Object {
  native method toString()
  native method className()

  native method ==(other)
  method !=(other) = !(self == other)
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
  override native method toString()
}

class Boolean inherits Object {
  native method negate()
  override native method toString()
}

class String inherits Object {
  override native method toString()
  native method +(other)
}

class Array inherits Object {
  override native method toString()
  native method add(element)
}


class Closure inherits Object {}

class Float inherits Number {
}

class Null inherits Object {
  override method toString() = "null"
}

object console {
  native method println(obj)
}
