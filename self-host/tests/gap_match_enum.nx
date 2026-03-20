// Test: match with enum (comprehensive)

enum Shape {
    Circle(radius: f64),
    Rect(w: f64, h: f64),
}

fn describe(s: Shape) -> i64 {
    match s {
        Circle(r) -> {
            print("circle")
            r
        }
        Rect(w, h) -> {
            print("rect")
            w
        }
    }
}

fn main() {
    let c = Circle(5)
    let r = Rect(3, 4)
    let v1 = describe(c)
    print(v1)
    let v2 = describe(r)
    print(v2)
}
