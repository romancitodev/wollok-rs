class Contador {
  const property leer = null
  const property crearAvance = null
}

object contadores {

  method pepe() = x => x + 1

  method desde(inicial) {
    let total = inicial
    const leer = { total }
    // Cada avance recuerda su paso y comparte el total de este contador.
    const crearAvance = { paso => { total = total + paso } }
    return new Contador(leer = leer, crearAvance = crearAvance)
  }
}

const goles = contadores.desde(0)
const sumarUno = goles.crearAvance().apply(1)
const sumarTres = goles.crearAvance().apply(3)

contadores.pepe().apply(1)

const puntos = contadores.desde(10)
const sumarDos = puntos.crearAvance().apply(2)

sumarUno.apply()
sumarTres.apply()
sumarTres.apply()
sumarDos.apply()

console.println("Goles: ", goles.leer().apply())     // 7
console.println("Puntos: ", puntos.leer().apply())  // 12
goles.leer().apply() == 7 && puntos.leer().apply() == 12
