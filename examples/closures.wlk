object contador {
/*
  method crear() {
    let n = 0
    const incrementar = { n = n + 1 } // Esto deberia ser un closure sin args
    const obtener = { n } // Esto deberia ser un closure sin args
    return [obtener, incrementar]
  }
  */

  method check2() = { x =>
    1 + 1
  return x
  }
  method check() = { x => x + 1 }
}

const valor = contador.check().apply(1)
const valor2 = contador.check2().apply(1)
console.println(valor)
console.println(valor2)
