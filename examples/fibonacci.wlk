object fibonacci {
  method de(n) {
    if (n < 2) {
      return n
    }
    return self.de(n - 1) + self.de(n - 2)
  }

  method mostrarDesde(i, hasta) {
    if (i <= hasta) {
      console.println("fib(" + i + ") = " + self.de(i))
      self.mostrarDesde(i + 1, hasta)
    }
  }
}

fibonacci.mostrarDesde(0, 20)
