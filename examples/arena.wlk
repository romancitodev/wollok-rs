// Arena: herencia con override, polimorfismo, `new` con nombres y con
// posicionales, initialize, recursion, && / ||, y un array para el resumen.
class Guerrero {
  const property nombre = "???"
  property vida = 100
  property fuerza = 10

  method danio() = fuerza
  method estaVivo() = vida > 0

  method recibir(cantidad) {
    vida = vida - cantidad
    if (vida < 0) {
      vida = 0
    }
  }

  method atacar(otro) {
    otro.recibir(self.danio())
  }

  override method toString() = describir()
  method describir() = nombre + " [" + vida.toString() + "]"
}

// Pega doble mientras le queden flechas.
class Arquero inherits Guerrero {
  property flechas = 3

  override method danio() {
    if (flechas > 0) {
      flechas = flechas - 1
      return fuerza * 2
    }
    return fuerza - 3
  }
}

// El initialize corre despues de los campos que vienen en el `new`.
class Mago inherits Guerrero {
  let mana = 0

  method initialize() {
    mana = 40
    vida = 70
  }

  override method danio() {
    if (mana >= 20) {
      mana = mana - 20
      return fuerza * 3
    }
    return fuerza
  }
}

// Argumentos posicionales: van directo a initialize.
class Torneo {
  let maximo = 0
  let jugados = 0

  method initialize(cantidad) {
    maximo = cantidad
  }

  method registrar() {
    jugados = jugados + 1
  }

  method completo() = jugados >= maximo
}

object arena {
  // Devuelve cuantas rondas duro el duelo.
  method duelo(a, b, ronda) {
    if (ronda > 8) {
      return ronda
    }
    if (a.estaVivo() && b.estaVivo()) {
      a.atacar(b)
      if (b.estaVivo()) {
        b.atacar(a)
      }
      return self.duelo(a, b, ronda + 1)
    }
    return ronda
  }
}

const aquiles = new Guerrero(nombre = "Aquiles", fuerza = 25)
const legolas = new Arquero(nombre = "Legolas", flechas = 2)
const gandalf = new Mago(nombre = "Gandalf")
const torneo = new Torneo(2)

console.println("Aquiles vs Legolas: " + arena.duelo(aquiles, legolas, 1).toString() + " rondas")
torneo.registrar()
console.println("torneo completo? " + torneo.completo().toString())

console.println("Gandalf vs Aquiles: " + arena.duelo(gandalf, aquiles, 1).toString() + " rondas")
torneo.registrar()
console.println("torneo completo? " + torneo.completo())

const resumen = [aquiles, legolas, gandalf]
console.println(resumen)
