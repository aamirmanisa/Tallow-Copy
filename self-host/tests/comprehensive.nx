// Comprehensive test: all gaps combined

enum Result {
    Ok(val: i64),
    Err(msg: String),
}

enum Color {
    Red,
    Green,
    Blue,
}

fn safe_div(a: i64, b: i64) -> Result {
    if b == 0 {
        return Err("zero")
    }
    Ok(a / b)
}

fn compute(x: i64) -> Result {
    let a = safe_div(x, 2)?
    let b = safe_div(a, 3)?
    Ok(a + b)
}

fn color_name(c: Color) -> i64 {
    match c {
        Red -> 1
        Green -> 2
        Blue -> 3
    }
}

fn main() {
    // Test if-let
    let r = Ok(100)
    if let Ok(v) = r {
        print(v)
    }

    // Test ? operator
    let c1 = compute(12)
    match c1 {
        Ok(v) -> print(v)
        Err(e) -> print(0)
    }

    // Test ? propagation on failure
    let c2 = compute(0)
    match c2 {
        Ok(v) -> print(v)
        Err(e) -> print(-1)
    }

    // Test simple enum match
    let cn = color_name(Green)
    print(cn)

    // While loop
    var i = 0
    while i < 3 {
        print(i)
        i = i + 1
    }

    // For loop
    for j in 0..3 {
        print(j + 10)
    }

    print("done")
}
