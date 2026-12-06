// Every `(` that opens an expression goes through `optional`
// (it first tries to parse a closure signature), which today clones
// every remaining token. Keeps D4's second cause visible in the bench.
const a = (1 + 2) * (3 + 4)
const b = ((a + 1) * (a - 1)) / (a + (2 * 3))
const c = (a * (b + (a - b))) + ((a + b) * (b - a))
const d = ((a + b) * (c - a)) / ((a * b) + (c * (a + 1)))
const e = (((a + 1) + (b + 2)) * ((c + 3) - (d + 4)))
const f = ((a)) + ((b)) + ((c)) + ((d)) + ((e))
const g = (a + (b + (c + (d + (e + (f + 1))))))
const h = ((((a * 2) + 3) * 4) + 5) * (b - (c - (d - e)))
const i = (a < b) && ((c > d) || (e == f))
const j = ((g + h) * (f + 1)) - ((a + b) / (c + 1))
