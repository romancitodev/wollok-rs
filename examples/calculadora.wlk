object calculadora {
  property memoria = 0

  method sumar(a, b) = a + b
  method restar(a, b) = a - b
  method multiplicar(a, b) = a * b
  method resto(a, b) = a % b

  method dividir(a, b) {
    if (b == 0) {
      console.println("no se puede dividir por cero")
      return 0
    }
    return a / b
  }

  method factorial(n) {
    if (n <= 1) {
      return 1
    }
    return n * self.factorial(n - 1)
  }

  method guardar(valor) {
    memoria = valor
  }
}

console.println("7 + 5 = " + calculadora.sumar(7, 5))
console.println("7 - 5 = " + calculadora.restar(7, 5))
console.println("7 * 5 = " + calculadora.multiplicar(7, 5))
console.println("7 / 5 = " + calculadora.dividir(7, 5))
console.println("7 % 5 = " + calculadora.resto(7, 5))
console.println("7 / 0 = " + calculadora.dividir(7, 0))
console.println("5! = " + calculadora.factorial(5))

calculadora.guardar(calculadora.sumar(40, 2))
console.println("memoria: " + calculadora.memoria())
console.println("es mayor a 10? ", calculadora.memoria() > 10)
console.println("es distinta de 42? ", calculadora.memoria() != 42)
console.println("negado: ", !(calculadora.memoria() == 42))
console.println([1, 2, 3])
