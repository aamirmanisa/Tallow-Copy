// Test: if-let expression (Gap 7)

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

fn main() {
    let result = Ok(42)
    if let Ok(x) = result {
        print("Got: ")
        print(x)
    } else {
        print("Error")
    }

    let bad = Err("oops")
    if let Ok(y) = bad {
        print("Should not print")
    } else {
        print("Correctly got error")
    }
}
