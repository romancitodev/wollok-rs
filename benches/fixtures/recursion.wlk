// Send-heavy tree recursion with params and a local: baseline for the VM's
// call overhead.
object arbol {
  method contar(n, acumulado) {
    if (n < 2) { return acumulado + 1 }
    const izquierda = self.contar(n - 1, acumulado)
    return self.contar(n - 2, izquierda)
  }
}

arbol.contar(18, 0)
