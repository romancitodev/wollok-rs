class A { method f() = 1 }
class B inherits A { override method f() = 10 + super() }
new B().f()
