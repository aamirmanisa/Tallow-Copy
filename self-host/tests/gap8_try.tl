// Test: ? operator (Gap 8)

enum Result {
    Ok(val: i64),
    Err(msg: String),
}

fn divide(a: i64, b: i64) -> Result {
    if b == 0 {
        return Err("division by zero")
    }
    Ok(a / b)
}

fn compute() -> Result {
    let x = divide(10, 2)?
    let y = divide(x, 0)?
    Ok(x + y)
}

fn main() {
    let r = compute()
    match r {
        Ok(v) -> print(v)
        Err(e) -> print("error caught")
    }
}
