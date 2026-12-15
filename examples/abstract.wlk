abstract class Animal {
  method speak() { console.println("Woof! I should not speak i guess") }
}

class Animal2 {
  abstract method speak()
}

class Dog inherits Animal {
}

const dog = new Dog()
// dog.speak()
