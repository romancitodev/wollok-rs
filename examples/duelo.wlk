// Dos instancias de la misma clase mandandose mensajes entre si.
class Personaje {
  const property nombre = "???"
  property vida = 100

  method estaVivo() = vida > 0

  method recibirDanio(cantidad) {
    vida = vida - cantidad
  }

  method atacar(otro) {
    otro.recibirDanio(20)
    console.println(nombre, " ataca a ", otro.nombre(), "! le quedan ", otro.vida(), " de vida")
  }
}

const goku = new Personaje(nombre = "Goku")
const vegeta = new Personaje(nombre = "Vegeta")

goku.atacar(vegeta)
vegeta.atacar(goku)
goku.atacar(vegeta)
vegeta.atacar(goku)

console.println(vegeta.nombre(), " sigue en pie? ", vegeta.estaVivo())
